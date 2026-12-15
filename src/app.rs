use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{DateTime, Local, Utc};
use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;

use crate::config::{self, AccountConfig, Config};
use crate::crypto;
use crate::http::{self, FetchError, FetchSuccess};
use crate::tray::{TrayIntent, TrayState};
use crate::ui;
use crate::usage::Usage;

pub const APP_TITLE: &str = "OpenCode Go 用量监控";
pub const LOGICAL_WIDTH: f32 = 760.0;
pub const LOGICAL_HEIGHT: f32 = 600.0;

const REFRESH_INTERVAL: Duration = Duration::from_secs(60);
const COPY_FEEDBACK: Duration = Duration::from_secs(2);
const MAX_KEY_CHARS: usize = 1024;

pub struct Account {
    pub id: u64,
    pub name: String,
    pub api_key_enc: String,
    /// 启动时 DPAPI 解密，仅内存。
    pub key: Option<String>,
    pub usage: Option<Usage>,
    pub last_updated: Option<DateTime<Local>>,
    pub from_cache: bool,
    pub error: Option<String>,
    pub auth_blocked: bool,
    pub fetching: bool,
    /// 编辑 Key 时 +1，用于丢弃旧请求结果。
    pub revision: u64,
    /// 0 = inference，1 = zen。
    pub preferred_path: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Dashboard,
    Overview,
    Form,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FormMode {
    Add,
    Edit(u64),
}

/// 总览明细的筛选条件；仅内存状态，不写入配置。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OverviewFilter {
    All,
    Healthy,
    Limited,
}

/// 总览明细的排序方式；仅内存状态。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OverviewSort {
    Default,
    HealthDesc,
    DaysAsc,
    DaysDesc,
}

/// 总览明细的布局；仅内存状态。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OverviewLayout {
    Table,
    Cards,
}

struct FetchJob {
    account_id: u64,
    revision: u64,
    key: String,
    install_id: String,
    preferred_path: usize,
}

pub enum WorkerMsg {
    Result {
        account_id: u64,
        revision: u64,
        outcome: Result<FetchSuccess, FetchError>,
    },
    CycleDone,
}

pub struct App {
    pub config: Config,
    pub accounts: Vec<Account>,
    pub selected: Option<u64>,
    pub view: View,
    pub form_mode: FormMode,
    pub form_error: Option<String>,
    /// 表单输入（egui 直接读写）。
    pub form_name: String,
    pub form_key: String,
    /// 主界面显示/隐藏 Key。
    pub show_key: bool,
    /// 表单密码框显示/隐藏。
    pub show_key_form: bool,
    pub fetching_cycle: bool,
    pub refresh_pending: bool,
    pub copied_until: Option<Instant>,
    pub confirm_delete: bool,
    pub sidebar_scroll: f32,
    pub overview_filter: OverviewFilter,
    pub overview_sort: OverviewSort,
    pub overview_layout: OverviewLayout,
    pub overview_search: String,
    /// 是否是从总览进入的 Dashboard（显示「返回总览」）；仅内存状态。
    pub overview_back: bool,
    /// 主窗口 HWND；灵动岛按主窗口所在显示器的工作区定位。
    pub root_hwnd: Option<isize>,
    pub island: crate::island::IslandState,
    /// 当前是否已收进托盘（主窗口与灵动岛都不可见）。
    pub hidden_to_tray: bool,
    /// 隐藏命令是否已真正生效（`IsWindowVisible` 观察到 false）；
    /// 生效之前不能把「窗口仍可见」当成外部恢复。
    hide_confirmed: bool,
    /// 托盘宿主窗口是否创建成功；失败时 × 始终直接退出。
    pub tray_available: bool,
    /// 托盘「退出」触发的关闭请求不再拦截。
    quitting: bool,
    tray: TrayState,
    pub startup_warning: Option<String>,
    /// 仅 debug 构建可置 true；release 始终 false。
    pub fixture_mode: bool,
    /// 下一次自动轮询的截止时刻。
    pub next_refresh: Instant,
    /// 进入表单时请求聚焦名称输入框。
    pub focus_name: bool,
    last_window_position: Option<(i32, i32)>,
    last_window_size: Option<(i32, i32)>,
    dark_title_bar: bool,
    ctx: egui::Context,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
}

impl App {
    pub fn new(ctx: egui::Context, mut config: Config, startup_warning: Option<String>) -> Self {
        config::ensure_install_id(&mut config);

        let mut accounts = Vec::with_capacity(config.accounts.len());
        for saved in &config.accounts {
            let key = crypto::unprotect(&saved.api_key_enc).ok();
            let decryption_failed = key.is_none();
            accounts.push(Account {
                id: saved.id,
                name: saved.name.clone(),
                api_key_enc: saved.api_key_enc.clone(),
                key,
                usage: saved.last_usage.clone(),
                last_updated: saved.last_updated.map(|dt| dt.with_timezone(&Local)),
                from_cache: saved.last_usage.is_some(),
                error: if decryption_failed {
                    Some("无法解密已保存的 API Key，请重新输入。".to_string())
                } else {
                    None
                },
                auth_blocked: decryption_failed,
                fetching: false,
                revision: 0,
                preferred_path: 0,
            });
        }

        let mut selected = config
            .selected_account
            .filter(|id| accounts.iter().any(|account| account.id == *id));
        if selected.is_none() {
            selected = accounts.first().map(|account| account.id);
        }

        let mut view = View::Dashboard;
        let mut form_mode = FormMode::Add;
        let mut form_error = None;
        if accounts.is_empty() {
            view = View::Form;
            form_error = startup_warning.clone();
        } else if let Some(id) = selected {
            let undecryptable = accounts
                .iter()
                .find(|account| account.id == id)
                .is_some_and(|account| account.key.is_none());
            if undecryptable {
                view = View::Form;
                form_mode = FormMode::Edit(id);
                form_error = Some("无法解密已保存的 API Key，请重新输入。".to_string());
            }
        }

        let mut form_name = String::new();
        let mut form_key = String::new();
        let mut focus_name = false;
        if view == View::Form {
            focus_name = true;
            if let FormMode::Edit(id) = form_mode {
                if let Some(account) = accounts.iter().find(|account| account.id == id) {
                    form_name = account.name.clone();
                    form_key = account.key.clone().unwrap_or_default();
                }
            }
        }

        let (tx, rx) = mpsc::channel();
        crate::tray::install_context(ctx.clone());
        let mut tray = TrayState::default();
        let tray_available = tray.ensure_created();
        Self {
            config,
            accounts,
            selected,
            view,
            form_mode,
            form_error,
            form_name,
            form_key,
            show_key: false,
            show_key_form: false,
            fetching_cycle: false,
            refresh_pending: false,
            copied_until: None,
            confirm_delete: false,
            sidebar_scroll: 0.0,
            overview_filter: OverviewFilter::All,
            overview_sort: OverviewSort::Default,
            overview_layout: OverviewLayout::Table,
            overview_search: String::new(),
            overview_back: false,
            root_hwnd: None,
            island: crate::island::IslandState::default(),
            hidden_to_tray: false,
            hide_confirmed: false,
            tray_available,
            quitting: false,
            tray,
            startup_warning,
            fixture_mode: false,
            next_refresh: Instant::now() + REFRESH_INTERVAL,
            focus_name,
            last_window_position: None,
            last_window_size: None,
            dark_title_bar: false,
            ctx,
            tx,
            rx,
        }
    }

    /// 启动后的第一个动作：调试数据或立即开始一轮抓取。
    pub fn begin(&mut self) {
        if self.try_load_fixture() {
            return;
        }
        if self.accounts.iter().any(|account| account.key.is_some()) {
            self.start_cycle(true);
        }
    }

    pub fn selected_account(&self) -> Option<&Account> {
        let id = self.selected?;
        self.accounts.iter().find(|account| account.id == id)
    }

    /// 编辑模式下的账户名；删除确认框使用。
    pub fn edit_account_name(&self) -> Option<&str> {
        let FormMode::Edit(id) = self.form_mode else {
            return None;
        };
        self.accounts
            .iter()
            .find(|account| account.id == id)
            .map(|account| account.name.as_str())
    }

    /// 调试数据读取/解析失败只显示警告并继续正常模式。
    fn try_load_fixture(&mut self) -> bool {
        #[cfg(debug_assertions)]
        {
            let Some(path) = std::env::var_os("OPENCODE_GO_MONITOR_FIXTURE") else {
                return false;
            };
            let path = std::path::PathBuf::from(path);
            let loaded = (|| -> Result<(), String> {
                let text = std::fs::read_to_string(&path)
                    .map_err(|err| format!("无法读取调试数据：{err}"))?;
                let usage = crate::usage::parse_usage(&text)
                    .map_err(|err| format!("无法解析调试数据：{err}"))?;
                let selected = self
                    .selected
                    .ok_or_else(|| "调试数据需要至少一个账户。".to_string())?;
                let account = self
                    .accounts
                    .iter_mut()
                    .find(|account| account.id == selected)
                    .ok_or_else(|| "调试数据需要至少一个账户。".to_string())?;
                account.usage = Some(usage);
                account.last_updated = Some(Local::now());
                account.from_cache = false;
                account.error = None;
                self.fixture_mode = true;
                Ok(())
            })();
            match loaded {
                Ok(()) => true,
                Err(message) => {
                    self.startup_warning = Some(message.clone());
                    if self.view == View::Form {
                        self.form_error = Some(message);
                    }
                    false
                }
            }
        }
        #[cfg(not(debug_assertions))]
        {
            false
        }
    }

    // ---- 轮询 ----------------------------------------------------------

    pub fn start_cycle(&mut self, include_auth_blocked: bool) {
        if self.fixture_mode {
            return;
        }
        if self.fetching_cycle {
            self.refresh_pending = true;
            return;
        }

        let install_id = self.config.install_id.clone();
        let mut jobs = Vec::new();
        for account in &self.accounts {
            if let Some(key) = &account.key {
                if include_auth_blocked || !account.auth_blocked {
                    jobs.push(FetchJob {
                        account_id: account.id,
                        revision: account.revision,
                        key: key.clone(),
                        install_id: install_id.clone(),
                        preferred_path: account.preferred_path,
                    });
                }
            }
        }

        self.next_refresh = Instant::now() + REFRESH_INTERVAL;
        if jobs.is_empty() {
            return;
        }

        self.fetching_cycle = true;
        self.refresh_pending = false;
        for job in &jobs {
            if let Some(account) = self
                .accounts
                .iter_mut()
                .find(|account| account.id == job.account_id)
            {
                account.fetching = true;
            }
        }

        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let spawn = thread::Builder::new()
            .name("usage-fetch".to_string())
            .stack_size(512 * 1024)
            .spawn(move || {
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    for job in jobs {
                        let outcome =
                            http::fetch_usage(&job.key, &job.install_id, job.preferred_path);
                        if tx
                            .send(WorkerMsg::Result {
                                account_id: job.account_id,
                                revision: job.revision,
                                outcome,
                            })
                            .is_err()
                        {
                            return;
                        }
                        ctx.request_repaint();
                    }
                }));
                // 即使线程主体 panic 也要收尾，否则轮询永远停摆。
                let _ = tx.send(WorkerMsg::CycleDone);
                ctx.request_repaint();
            });

        if spawn.is_err() {
            self.fetching_cycle = false;
            for account in &mut self.accounts {
                account.fetching = false;
            }
            self.startup_warning = Some("无法启动网络线程。".to_string());
            self.next_refresh = Instant::now() + REFRESH_INTERVAL;
        }
    }

    fn drain_worker(&mut self) {
        let mut drained = false;
        loop {
            match self.rx.try_recv() {
                Ok(message) => {
                    self.on_worker_msg(message);
                    drained = true;
                }
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        if drained {
            self.ctx.request_repaint();
        }
    }

    pub fn on_worker_msg(&mut self, msg: WorkerMsg) {
        match msg {
            WorkerMsg::Result {
                account_id,
                revision,
                outcome,
            } => {
                let Some(index) = self
                    .accounts
                    .iter()
                    .position(|account| account.id == account_id)
                else {
                    return;
                };
                if self.accounts[index].revision != revision {
                    return;
                }
                match outcome {
                    Ok(success) => {
                        let account = &mut self.accounts[index];
                        account.usage = Some(success.usage);
                        account.last_updated = Some(Local::now());
                        account.from_cache = false;
                        account.error = None;
                        account.auth_blocked = false;
                        account.preferred_path = success.path_index;
                        account.fetching = false;
                        self.startup_warning = None;
                        self.persist_account_cache(index);
                    }
                    Err(error) => {
                        let account = &mut self.accounts[index];
                        if matches!(error.status, Some(404) | Some(405)) {
                            // 两个端点都失败；下一次从文档主端点重新开始。
                            account.preferred_path = 0;
                        }
                        account.error = Some(error.message);
                        account.auth_blocked = error.auth;
                        account.fetching = false;
                        account.from_cache = account.usage.is_some();
                    }
                }
            }
            WorkerMsg::CycleDone => {
                self.fetching_cycle = false;
                for account in &mut self.accounts {
                    account.fetching = false;
                }
                self.next_refresh = Instant::now() + REFRESH_INTERVAL;
                if self.refresh_pending {
                    self.refresh_pending = false;
                    self.start_cycle(true);
                }
            }
        }
    }

    fn persist_account_cache(&mut self, index: usize) {
        let account = &self.accounts[index];
        if let Some(saved) = self
            .config
            .accounts
            .iter_mut()
            .find(|saved| saved.id == account.id)
        {
            saved.last_usage = account.usage.clone();
            saved.last_updated = account.last_updated.map(|dt| dt.with_timezone(&Utc));
        }
        let _ = config::save(&self.config);
    }

    /// 每帧调用：排空网络结果、按 `Instant` 截止时刻触发轮询与复制反馈。
    pub fn tick(&mut self) {
        self.normalize_view();
        self.drain_worker();
        let now = Instant::now();
        if !self.fixture_mode {
            if now >= self.next_refresh && !self.fetching_cycle {
                self.start_cycle(false);
            }
            self.ctx
                .request_repaint_after(self.next_refresh.saturating_duration_since(now));
        }
        if let Some(until) = self.copied_until {
            if now >= until {
                self.copied_until = None;
            } else {
                self.ctx.request_repaint_after(until - now);
            }
        }
        // 灵动岛是 immediate viewport：悬停检测与收起计时只在父窗口重绘时运行，
        // 因此空闲节奏必须短于 140ms 悬停阈值才能及时响应，刷新中再提高到 10fps 供图标旋转。
        if self.config.island_enabled {
            self.ctx.request_repaint_after(if self.fetching_cycle {
                Duration::from_millis(100)
            } else {
                Duration::from_millis(200)
            });
        }
    }

    // ---- 账户与视图 ----------------------------------------------------

    pub fn select_account(&mut self, id: u64) {
        if self.selected == Some(id) {
            return;
        }
        self.selected = Some(id);
        self.show_key = false;
        self.copied_until = None;
        self.config.selected_account = Some(id);
        let _ = config::save(&self.config);
    }

    /// 从侧栏或总览表格选择账户：选中并回到该账户的 Dashboard。
    pub fn open_account(&mut self, id: u64) {
        self.overview_back = self.view == View::Overview;
        self.select_account(id);
        self.view = View::Dashboard;
        self.confirm_delete = false;
    }

    /// 总览只在多于一个账户时可用。
    pub fn open_overview(&mut self) {
        if self.accounts.len() < 2 {
            return;
        }
        self.view = View::Overview;
        self.overview_back = false;
        self.confirm_delete = false;
        self.show_key = false;
        self.copied_until = None;
    }

    /// 侧栏与灵动岛设置页共用的开关：关闭时立刻重置灵动岛内部状态。
    pub fn set_island_enabled(&mut self, enabled: bool) {
        if self.config.island_enabled == enabled {
            return;
        }
        self.config.island_enabled = enabled;
        if !enabled {
            self.island.reset();
        }
        let _ = config::save(&self.config);
        self.ctx.request_repaint();
    }

    pub fn set_island_anchor(&mut self, anchor: config::IslandAnchor) {
        if self.config.island_anchor == anchor {
            return;
        }
        self.config.island_anchor = anchor;
        let _ = config::save(&self.config);
        self.ctx.request_repaint();
    }

    pub fn set_island_auto_collapse(&mut self, enabled: bool) {
        if self.config.island_auto_collapse == enabled {
            return;
        }
        self.config.island_auto_collapse = enabled;
        let _ = config::save(&self.config);
        self.ctx.request_repaint();
    }

    pub fn set_close_action(&mut self, action: config::CloseAction) {
        if self.config.close_action == action {
            return;
        }
        self.config.close_action = action;
        let _ = config::save(&self.config);
        self.ctx.request_repaint();
    }

    // ---- 关闭与托盘 ----------------------------------------------------

    /// 托盘点击/菜单动作；隐藏期间也要排空，否则无法恢复窗口。
    fn handle_tray_events(&mut self) {
        while let Some(intent) = self.tray.take_intent() {
            match intent {
                TrayIntent::Show => self.restore_from_tray(),
                TrayIntent::Quit => self.quit_from_tray(),
            }
        }
    }

    /// 拦截右上角 ×：设置为托盘时取消关闭并隐藏窗口，否则放行。
    fn handle_close_request(&mut self) {
        if !self.ctx.input(|input| input.viewport().close_requested()) {
            return;
        }
        let to_tray = self.config.close_action == config::CloseAction::Tray
            && !self.quitting
            && self.tray_available;
        if !to_tray {
            self.tray.shutdown();
            return;
        }
        self.ctx
            .send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::CancelClose);
        if self.hidden_to_tray {
            return;
        }
        self.persist_window_position();
        // 托盘图标没加上就不能隐藏：否则窗口消失且没有恢复入口。
        if !self.tray.show() {
            self.hidden_to_tray = false;
            return;
        }
        self.hidden_to_tray = true;
        self.hide_confirmed = false;
        // 灵动岛窗口在下一帧被销毁；重置后恢复时按当前停靠位置重新创建。
        self.island.reset();
        self.ctx.send_viewport_cmd_to(
            egui::ViewportId::ROOT,
            egui::ViewportCommand::Visible(false),
        );
        self.ctx.send_viewport_cmd_to(
            crate::island::viewport_id(),
            egui::ViewportCommand::Visible(false),
        );
        self.ctx.request_repaint();
    }

    /// 从托盘恢复主窗口与灵动岛；图标只应在隐藏期间存在。
    fn restore_from_tray(&mut self) {
        if !self.hidden_to_tray {
            return;
        }
        self.hidden_to_tray = false;
        self.hide_confirmed = false;
        self.tray.hide();
        self.island.reset();
        self.ctx
            .send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Visible(true));
        self.ctx.send_viewport_cmd_to(
            egui::ViewportId::ROOT,
            egui::ViewportCommand::Minimized(false),
        );
        self.ctx
            .send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
        self.ctx.send_viewport_cmd_to(
            crate::island::viewport_id(),
            egui::ViewportCommand::Visible(true),
        );
        self.ctx.request_repaint();
    }

    fn quit_from_tray(&mut self) {
        self.quitting = true;
        self.tray.shutdown();
        self.ctx
            .send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
        self.ctx.request_repaint();
    }

    /// 第二个实例通过 `ShowWindow(SW_RESTORE)` 唤醒隐藏窗口时，同步恢复状态。
    fn restore_if_externally_shown(&mut self) {
        if !self.hidden_to_tray {
            return;
        }
        let Some(hwnd) = self.root_hwnd else {
            return;
        };
        let hwnd = HWND(hwnd as *mut std::ffi::c_void);
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
            // 隐藏命令已经生效，之后再次可见就一定是外部唤醒。
            self.hide_confirmed = true;
            return;
        }
        if !self.hide_confirmed {
            // 隐藏命令尚未在视口层生效，这一帧的可见状态不能当外部恢复。
            return;
        }
        self.hidden_to_tray = false;
        self.hide_confirmed = false;
        self.tray.hide();
        self.island.reset();
        self.ctx
            .send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Visible(true));
        self.ctx.send_viewport_cmd_to(
            crate::island::viewport_id(),
            egui::ViewportCommand::Visible(true),
        );
        self.ctx.request_repaint();
    }

    /// 灵动岛需要用户回到主窗口时调用：恢复、置前并聚焦。
    pub fn focus_main_window(&self) {
        self.ctx
            .send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Visible(true));
        self.ctx.send_viewport_cmd_to(
            egui::ViewportId::ROOT,
            egui::ViewportCommand::Minimized(false),
        );
        self.ctx
            .send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
    }

    /// 从灵动岛打开某个账户：切换主窗口视图、收起胶囊并置前主窗口。
    pub fn open_from_island(&mut self, id: u64) {
        self.open_account(id);
        self.island.collapse();
        self.focus_main_window();
    }

    /// 下一次自动刷新剩余秒数，供状态栏倒计时。
    pub fn seconds_until_refresh(&self) -> i64 {
        self.next_refresh
            .saturating_duration_since(Instant::now())
            .as_secs()
            .min(60) as i64
    }

    /// 账户数量回落到 1 个时总览自动收起；0 个时回到添加表单。
    fn normalize_view(&mut self) {
        if self.view != View::Overview {
            return;
        }
        if self.accounts.is_empty() {
            self.view = View::Form;
            self.form_mode = FormMode::Add;
            self.form_name.clear();
            self.form_key.clear();
            self.form_error = self.startup_warning.clone();
            self.show_key_form = false;
            self.focus_name = true;
        } else if self.accounts.len() == 1 {
            self.view = View::Dashboard;
        }
    }

    pub fn open_form(&mut self, mode: FormMode) {
        self.view = View::Form;
        self.form_mode = mode;
        self.show_key_form = false;
        self.form_error = self.startup_warning.clone();
        self.confirm_delete = false;

        let account = match mode {
            FormMode::Add => None,
            FormMode::Edit(id) => self.accounts.iter().find(|account| account.id == id),
        };
        self.form_name = account
            .map(|account| account.name.clone())
            .unwrap_or_default();
        self.form_key = account
            .and_then(|account| account.key.clone())
            .unwrap_or_default();
        if account.is_some_and(|account| account.key.is_none()) {
            self.form_error = Some("无法解密已保存的 API Key，请重新输入。".to_string());
        }
        self.focus_name = true;
    }

    pub fn cancel_form(&mut self) {
        if self.accounts.is_empty() {
            return;
        }
        self.view = View::Dashboard;
        self.form_error = None;
        self.confirm_delete = false;
    }

    pub fn save_form(&mut self) {
        let name = self.form_name.trim().to_string();
        let key = self.form_key.trim().to_string();

        if let Err(message) = self.validate(&name, &key) {
            self.form_error = Some(message);
            return;
        }

        let encrypted = match crypto::protect(&key) {
            Ok(encrypted) => encrypted,
            Err(message) => {
                self.form_error = Some(message);
                return;
            }
        };

        match self.form_mode {
            FormMode::Add => self.commit_add(name, key, encrypted),
            FormMode::Edit(id) => self.commit_edit(id, name, key, encrypted),
        }
    }

    fn validate(&self, name: &str, key: &str) -> Result<(), String> {
        if name.is_empty() {
            return Err("请输入账户名称。".to_string());
        }
        if name.chars().count() > 64 {
            return Err("账户名称不能超过 64 个字符。".to_string());
        }
        if name.contains('\n') || name.contains('\t') {
            return Err("账户名称不能包含换行或制表符。".to_string());
        }
        let lowered = name.to_lowercase();
        let editing = match self.form_mode {
            FormMode::Edit(id) => Some(id),
            FormMode::Add => None,
        };
        if self
            .accounts
            .iter()
            .any(|account| Some(account.id) != editing && account.name.to_lowercase() == lowered)
        {
            return Err("该账户名称已存在。".to_string());
        }
        if key.is_empty() {
            return Err("请输入 API Key。".to_string());
        }
        if key.chars().any(char::is_whitespace) {
            return Err("API Key 不能包含空格。".to_string());
        }
        if key.chars().count() > MAX_KEY_CHARS {
            return Err("API Key 过长。".to_string());
        }
        Ok(())
    }

    fn commit_add(&mut self, name: String, key: String, encrypted: String) {
        let existing: Vec<u64> = self.accounts.iter().map(|account| account.id).collect();
        let id = config::generate_account_id(&existing);
        let mut candidate = self.config.clone();
        candidate.accounts.push(AccountConfig {
            id,
            name: name.clone(),
            api_key_enc: encrypted.clone(),
            last_usage: None,
            last_updated: None,
        });
        candidate.selected_account = Some(id);
        if let Err(message) = config::save(&candidate) {
            self.form_error = Some(message);
            return;
        }

        self.config = candidate;
        self.accounts.push(Account {
            id,
            name,
            api_key_enc: encrypted,
            key: Some(key),
            usage: None,
            last_updated: None,
            from_cache: false,
            error: None,
            auth_blocked: false,
            fetching: false,
            revision: 0,
            preferred_path: 0,
        });
        self.selected = Some(id);
        self.view = View::Dashboard;
        self.form_error = None;
        self.startup_warning = None;
        self.copied_until = None;
        self.show_key = false;
        self.focus_name = false;
        self.start_cycle(true);
    }

    fn commit_edit(&mut self, id: u64, name: String, key: String, encrypted: String) {
        let Some(index) = self.accounts.iter().position(|account| account.id == id) else {
            return;
        };

        let mut candidate = self.config.clone();
        if let Some(saved) = candidate.accounts.iter_mut().find(|saved| saved.id == id) {
            saved.name = name.clone();
            saved.api_key_enc = encrypted.clone();
            saved.last_usage = None;
            saved.last_updated = None;
        } else {
            return;
        }
        if let Err(message) = config::save(&candidate) {
            self.form_error = Some(message);
            return;
        }

        self.config = candidate;
        let account = &mut self.accounts[index];
        account.name = name;
        account.api_key_enc = encrypted;
        account.key = Some(key);
        account.usage = None;
        account.last_updated = None;
        account.from_cache = false;
        account.error = None;
        account.auth_blocked = false;
        account.revision = account.revision.wrapping_add(1);
        self.view = View::Dashboard;
        self.form_error = None;
        self.startup_warning = None;
        self.copied_until = None;
        self.show_key = false;
        self.focus_name = false;
        self.start_cycle(true);
    }

    pub fn delete_account(&mut self) {
        let FormMode::Edit(id) = self.form_mode else {
            return;
        };
        let Some(index) = self.accounts.iter().position(|account| account.id == id) else {
            return;
        };

        let remaining: Vec<u64> = self
            .accounts
            .iter()
            .filter(|account| account.id != id)
            .map(|account| account.id)
            .collect();
        let new_selection = if remaining.is_empty() {
            None
        } else {
            Some(remaining[index.min(remaining.len() - 1)])
        };

        let mut candidate = self.config.clone();
        candidate.accounts.retain(|saved| saved.id != id);
        candidate.selected_account = new_selection;
        if let Err(message) = config::save(&candidate) {
            self.form_error = Some(message);
            return;
        }

        self.config = candidate;
        self.accounts.remove(index);
        self.selected = new_selection;
        self.copied_until = None;
        self.show_key = false;
        if self.accounts.is_empty() {
            self.view = View::Form;
            self.form_mode = FormMode::Add;
            self.form_name.clear();
            self.form_key.clear();
            self.form_error = self.startup_warning.clone();
            self.show_key_form = false;
            self.focus_name = true;
        } else {
            self.view = View::Dashboard;
            self.form_error = None;
        }
    }

    pub fn copy_key(&mut self) {
        let Some(key) = self
            .selected_account()
            .and_then(|account| account.key.clone())
        else {
            return;
        };
        self.ctx.copy_text(key);
        self.copied_until = Some(Instant::now() + COPY_FEEDBACK);
    }

    fn apply_dark_title_bar(&mut self, frame: &eframe::Frame) {
        let Ok(handle) = frame.window_handle() else {
            return;
        };
        if let RawWindowHandle::Win32(window) = handle.as_raw() {
            let hwnd = HWND(window.hwnd.get() as *mut std::ffi::c_void);
            self.root_hwnd = Some(hwnd.0 as isize);
            if !self.dark_title_bar {
                crate::apply_dark_title_bar(hwnd);
                self.dark_title_bar = true;
            }
        }
    }

    fn observe_window(&mut self) {
        self.restore_if_externally_shown();
        let (outer, inner, minimized) = self.ctx.input(|input| {
            let viewport = input.viewport();
            (viewport.outer_rect, viewport.inner_rect, viewport.minimized)
        });
        if minimized == Some(true) {
            return;
        }
        if let Some(rect) = outer {
            self.last_window_position =
                Some((rect.min.x.round() as i32, rect.min.y.round() as i32));
        }
        if let Some(rect) = inner {
            if rect.width() > 0.0 && rect.height() > 0.0 {
                self.last_window_size =
                    Some((rect.width().round() as i32, rect.height().round() as i32));
            }
        }
    }

    fn persist_window_position(&mut self) {
        if let Some((x, y)) = self.last_window_position {
            self.config.window_x = Some(x);
            self.config.window_y = Some(y);
        }
        if let Some((w, h)) = self.last_window_size {
            self.config.window_w = Some(w.max(LOGICAL_WIDTH as i32));
            self.config.window_h = Some(h.max(LOGICAL_HEIGHT as i32));
        }
        let _ = config::save(&self.config);
    }
}

impl eframe::App for App {
    /// 窗口隐藏或最小化时 eframe 只调用这里：排空托盘动作、处理关闭请求。
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_tray_events();
        // 最小化且无子视口时 eframe 只跑 logic，关闭请求也必须在这里被拦下。
        self.handle_close_request();
        if self.hidden_to_tray {
            self.restore_if_externally_shown();
        }
        if self.hidden_to_tray {
            // 图标可能在 NIM_ADD 瞬时失败或 explorer 重启后消失，隐藏期间自愈。
            if !self.tray.visible() {
                self.tray.show();
            }
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.apply_dark_title_bar(frame);
        self.observe_window();
        self.handle_close_request();
        if self.hidden_to_tray {
            return;
        }
        self.tick();
        ui::show(self, ui);

        if self.config.island_enabled {
            // 立即视口会借用 App；先克隆 Context，避免与主界面绘制冲突。
            let ctx = self.ctx.clone();
            crate::island::show(self, &ctx);
        }
    }

    /// 主窗口未开 transparent，DWM 忽略其 alpha，`ui::show` 每帧铺 `BG`；
    /// 子视口（灵动岛）因此从第一帧起就是透明清屏。
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.persist_window_position();
        self.tray.shutdown();
    }
}
