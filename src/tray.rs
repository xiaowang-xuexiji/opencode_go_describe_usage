//! 系统托盘：一个隐藏的普通顶层窗口 + `Shell_NotifyIconW`。
//!
//! 不用 `HWND_MESSAGE` 消息窗口，因为 `TaskbarCreated` 是广播消息，
//! 只有顶层窗口才能收到（explorer 重启后需要重新添加图标）。

use std::ffi::c_void;
use std::mem::size_of;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering};
use std::sync::{LazyLock, OnceLock};

use eframe::egui;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIN_SELECT,
    NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    GetCursorPos, GetSystemMetrics, LoadIconW, LoadImageW, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, SetForegroundWindow, TrackPopupMenu, CW_USEDEFAULT, HICON,
    IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, LR_SHARED, MF_STRING, SM_CXSMICON, SM_CYSMICON,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_APP, WM_COMMAND, WM_LBUTTONUP, WM_NULL,
    WM_RBUTTONUP, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
};

const CLASS_NAME: &str = "opencode_go_monitor_tray";
const TRAY_TIP: &str = "OpenCode Go 用量监控";
const TRAY_ID: u32 = 1;
const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
const MENU_OPEN: usize = 1001;
const MENU_QUIT: usize = 1002;
const INTENT_NONE: u8 = 0;
const INTENT_SHOW: u8 = 1;
const INTENT_QUIT: u8 = 2;

/// 托盘菜单或图标点击产生的一次性动作。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrayIntent {
    Show,
    Quit,
}

static TRAY_CTX: OnceLock<egui::Context> = OnceLock::new();
static TRAY_INTENT: AtomicU8 = AtomicU8::new(INTENT_NONE);
static TRAY_ICON_VISIBLE: AtomicBool = AtomicBool::new(false);
static TRAY_ICON: AtomicIsize = AtomicIsize::new(0);
static TASKBAR_CREATED: LazyLock<u32> = LazyLock::new(|| {
    let name = wide("TaskbarCreated");
    unsafe { RegisterWindowMessageW(PCWSTR::from_raw(name.as_ptr())) }
});

/// 保存 UI 线程的 `egui::Context`，wndproc 用它唤醒可能已隐藏的窗口。
pub fn install_context(ctx: egui::Context) {
    let _ = TRAY_CTX.set(ctx);
}

/// 托盘图标与其隐藏宿主窗口；只在 UI 线程上使用。
pub struct TrayState {
    hwnd: Option<isize>,
    visible: bool,
}

impl Default for TrayState {
    fn default() -> Self {
        Self {
            hwnd: None,
            visible: false,
        }
    }
}

impl TrayState {
    /// 幂等创建宿主窗口；失败时返回 false，调用方应退回「直接退出」行为。
    pub fn ensure_created(&mut self) -> bool {
        if self.hwnd.is_some() {
            return true;
        }
        let class = wide(CLASS_NAME);
        let title = wide("OpenCode Go 托盘");
        let instance = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
        let hinstance = HINSTANCE(instance.0);
        let wndclass = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance,
            hIcon: load_icon(),
            lpszClassName: PCWSTR::from_raw(class.as_ptr()),
            ..Default::default()
        };
        // 类可能已在本进程注册过（幂等重建）；ATOM 为 0 时 CreateWindowExW 仍可能成功。
        unsafe { RegisterClassW(&wndclass) };
        let created = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                PCWSTR::from_raw(class.as_ptr()),
                PCWSTR::from_raw(title.as_ptr()),
                WS_OVERLAPPED,
                CW_USEDEFAULT,
                0,
                CW_USEDEFAULT,
                0,
                None,
                None,
                Some(hinstance),
                None,
            )
        };
        match created {
            Ok(hwnd) if !hwnd.0.is_null() => {
                self.hwnd = Some(hwnd.0 as isize);
                true
            }
            _ => false,
        }
    }

    /// 通知区域是否已确认存在图标（`NIM_ADD` 成功且未被 explorer 重启清掉）。
    pub fn visible(&self) -> bool {
        self.visible && TRAY_ICON_VISIBLE.load(Ordering::SeqCst)
    }

    /// 在通知区域添加图标；主窗口隐藏期间调用。
    ///
    /// 返回 false 表示这次没能显示图标，调用方必须放弃隐藏窗口，
    /// 否则进程会既没有窗口也没有托盘入口。
    pub fn show(&mut self) -> bool {
        if self.visible() {
            return true;
        }
        // 图标可能已不在通知区域（explorer 重启或上次 NIM_ADD 失败），重新添加。
        self.visible = false;
        if self.hwnd.is_none() && !self.ensure_created() {
            return false;
        }
        let Some(hwnd) = self.hwnd else {
            return false;
        };
        if !add_icon(HWND(hwnd as *mut c_void)) {
            return false;
        }
        self.visible = true;
        true
    }

    /// 移除图标；主窗口恢复可见或退出时调用。
    pub fn hide(&mut self) {
        self.visible = false;
        TRAY_ICON_VISIBLE.store(false, Ordering::SeqCst);
        let Some(hwnd) = self.hwnd else {
            return;
        };
        remove_icon(HWND(hwnd as *mut c_void));
    }

    /// 移除图标并销毁隐藏窗口；退出路径与 `Drop` 共用。
    pub fn shutdown(&mut self) {
        self.hide();
        TRAY_INTENT.store(INTENT_NONE, Ordering::SeqCst);
        let Some(hwnd) = self.hwnd.take() else {
            return;
        };
        unsafe {
            let _ = DestroyWindow(HWND(hwnd as *mut c_void));
        }
    }

    /// 取走一次点击/菜单产生的动作；每帧在 UI 线程上排空。
    pub fn take_intent(&mut self) -> Option<TrayIntent> {
        match TRAY_INTENT.swap(INTENT_NONE, Ordering::SeqCst) {
            INTENT_SHOW => Some(TrayIntent::Show),
            INTENT_QUIT => Some(TrayIntent::Quit),
            _ => None,
        }
    }
}

impl Drop for TrayState {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 记录动作并唤醒 eframe；窗口隐藏时也能立刻处理。
///
/// 退出优先：排队中的退出不会被随后的打开覆盖，避免菜单里的「退出」丢失。
fn set_intent(intent: u8) {
    loop {
        let current = TRAY_INTENT.load(Ordering::SeqCst);
        if current == INTENT_QUIT || current == intent {
            break;
        }
        if TRAY_INTENT
            .compare_exchange(current, intent, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            break;
        }
    }
    if let Some(ctx) = TRAY_CTX.get() {
        ctx.request_repaint();
    }
}

/// 优先使用 `assets/app.rc` 嵌入的图标，失败时退回系统默认应用图标。
fn load_icon() -> HICON {
    let cached = TRAY_ICON.load(Ordering::Relaxed);
    if cached != 0 {
        return HICON(cached as *mut c_void);
    }
    let instance = unsafe { GetModuleHandleW(None) }.unwrap_or_default();
    let width = unsafe { GetSystemMetrics(SM_CXSMICON) };
    let height = unsafe { GetSystemMetrics(SM_CYSMICON) };
    let loaded = unsafe {
        LoadImageW(
            Some(HINSTANCE(instance.0)),
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            width,
            height,
            LR_DEFAULTCOLOR | LR_SHARED,
        )
    };
    let icon = match loaded {
        Ok(handle) if !handle.0.is_null() => HICON(handle.0),
        _ => unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default(),
    };
    TRAY_ICON.store(icon.0 as isize, Ordering::Relaxed);
    icon
}

fn add_icon(hwnd: HWND) -> bool {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: load_icon(),
        ..Default::default()
    };
    let tip: Vec<u16> = TRAY_TIP.encode_utf16().take(127).collect();
    for (slot, unit) in data.szTip.iter_mut().zip(tip) {
        *slot = unit;
    }
    let added = unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool();
    if added {
        TRAY_ICON_VISIBLE.store(true, Ordering::SeqCst);
    }
    added
}

fn remove_icon(hwnd: HWND) {
    let data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        uFlags: NIF_ICON,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

/// explorer 重启后广播的消息号，用来重新添加图标。
fn taskbar_created_message() -> u32 {
    *TASKBAR_CREATED
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // 托盘回调跑在 winit 的消息泵里；任何 panic 都不能穿过 extern "system" 边界。
    catch_unwind(AssertUnwindSafe(|| unsafe {
        tray_proc(hwnd, msg, wparam, lparam)
    }))
    .unwrap_or(LRESULT(0))
}

unsafe fn tray_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == taskbar_created_message() {
        // 先标记丢失再重加；失败时隐藏轮询会在 200ms 内重试。
        if TRAY_ICON_VISIBLE.swap(false, Ordering::SeqCst) {
            add_icon(hwnd);
        }
        return LRESULT(0);
    }
    if msg == WM_TRAY_CALLBACK {
        let event = (lparam.0 & 0xFFFF) as u32;
        if event == WM_LBUTTONUP || event == NIN_SELECT {
            set_intent(INTENT_SHOW);
        } else if event == WM_RBUTTONUP {
            show_menu(hwnd);
        }
        return LRESULT(0);
    }
    if msg == WM_COMMAND {
        match wparam.0 & 0xFFFF {
            MENU_OPEN => set_intent(INTENT_SHOW),
            MENU_QUIT => set_intent(INTENT_QUIT),
            _ => {}
        }
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

/// 托盘右键菜单。`TrackPopupMenu` 会跑嵌套消息循环，期间 `WM_COMMAND` 回到 `wndproc`。
unsafe fn show_menu(hwnd: HWND) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let open = wide("打开主窗口");
    let quit = wide("退出");
    let _ = AppendMenuW(menu, MF_STRING, MENU_OPEN, PCWSTR::from_raw(open.as_ptr()));
    let _ = AppendMenuW(menu, MF_STRING, MENU_QUIT, PCWSTR::from_raw(quit.as_ptr()));

    let mut point = POINT::default();
    if GetCursorPos(&mut point).is_err() {
        point = POINT { x: 0, y: 0 };
    }
    // 先置前隐藏窗口，弹出菜单才会在点击别处时自动关闭。
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(
        menu,
        TPM_BOTTOMALIGN | TPM_LEFTALIGN | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        None,
        hwnd,
        None,
    );
    // Shell 文档建议在通知区域菜单后补一条无害消息，收尾任务切换。
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
}
