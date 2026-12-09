use std::f32::consts::FRAC_PI_2;

use chrono::Utc;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Frame, Id, Key, Margin, Modifiers, Pos2, Response,
    RichText, Role, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, Vec2, WidgetInfo,
};

use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};

use crate::app::{
    Account, App, FormMode, OverviewFilter, OverviewLayout, OverviewSort, View,
};
use crate::usage::{self, Meter, Severity};

pub const BG: Color32 = Color32::from_rgb(0x0D, 0x11, 0x17);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x10, 0x15, 0x1C);
pub const CARD: Color32 = Color32::from_rgb(0x16, 0x1B, 0x22);
pub const INPUT_BG: Color32 = Color32::from_rgb(0x0D, 0x11, 0x17);
pub const BORDER: Color32 = Color32::from_rgb(0x21, 0x26, 0x2D);
pub const TEXT: Color32 = Color32::from_rgb(0xE6, 0xED, 0xF3);
pub const MUTED: Color32 = Color32::from_rgb(0x8B, 0x94, 0x9E);
pub const ACCENT: Color32 = Color32::from_rgb(0x2F, 0x81, 0xF7);
const ACCENT_HOVER: Color32 = Color32::from_rgb(0x4C, 0x94, 0xFF);
const ACCENT_PRESSED: Color32 = Color32::from_rgb(0x1F, 0x6F, 0xE0);
const SELECTED: Color32 = Color32::from_rgb(0x1F, 0x2A, 0x3A);
const ROW_HOVER: Color32 = Color32::from_rgb(0x1B, 0x22, 0x2C);
pub const SUCCESS: Color32 = Color32::from_rgb(0x3F, 0xB9, 0x50);
pub const WARNING: Color32 = Color32::from_rgb(0xD2, 0x99, 0x22);
pub const DANGER: Color32 = Color32::from_rgb(0xF8, 0x51, 0x49);
const BUTTON: Color32 = Color32::from_rgb(0x21, 0x26, 0x2D);
const BUTTON_HOVER: Color32 = Color32::from_rgb(0x30, 0x36, 0x3D);
const BUTTON_PRESSED: Color32 = Color32::from_rgb(0x17, 0x1C, 0x23);
const DARK_TEXT: Color32 = Color32::from_rgb(0x0B, 0x0F, 0x14);
const DANGER_HOVER_BG: Color32 = Color32::from_rgb(0x1B, 0x14, 0x17);
const PILL_SUCCESS_BG: Color32 = Color32::from_rgb(0x12, 0x26, 0x1A);
const PILL_WARNING_BG: Color32 = Color32::from_rgb(0x2A, 0x21, 0x10);
const PILL_DANGER_BG: Color32 = Color32::from_rgb(0x2D, 0x15, 0x17);
const PILL_ACCENT_BG: Color32 = Color32::from_rgb(0x13, 0x22, 0x38);
const PILL_GRAY_BG: Color32 = Color32::from_rgb(0x1C, 0x21, 0x28);

/// GDI 字体以磅为单位；egui 的逻辑点等于 96 DPI 下的像素。
const CONTENT_TITLE_PT: f32 = 20.0 * 4.0 / 3.0;
const CARD_TITLE_PT: f32 = 11.0 * 4.0 / 3.0;
const BODY_PT: f32 = 10.0 * 4.0 / 3.0;
const SMALL_PT: f32 = 9.0 * 4.0 / 3.0;
const NUMBER_PT: f32 = 28.0 * 4.0 / 3.0;
const KEY_PT: f32 = 10.0 * 4.0 / 3.0;

const ROW_PITCH: f32 = 48.0;
const ROW_HEIGHT: f32 = 44.0;

// 总览页纵向预算（96 DPI 逻辑点；内容列起点 248、右边距 20、底边距 20）
const OV_KPI_TOP: f32 = 88.0; // 2×2：2*72 + 10
const OV_KPI_H: f32 = 72.0;
const OV_KPI_GAP_X: f32 = 16.0;
const OV_KPI_GAP_Y: f32 = 10.0;
const OV_TOOLBAR_TOP: f32 = 254.0; // 两行工具条：2*28 + 8
const OV_TOOLBAR_H: f32 = 28.0;
const OV_TOOLBAR_GAP: f32 = 8.0;
const OV_LIST_TOP: f32 = 330.0;
/// 列表底部渐隐高度：被视口截断的半行用 16pt 的 BG 渐隐提示“下面还有”。
const OV_FADE_H: f32 = 16.0;
/// 列表顶部渐隐高度：滚离顶部后，被列头截断的半行用 10pt 的 BG 渐隐提示“上面还有”。
const OV_TOP_FADE_H: f32 = 10.0;
const OV_TABLE_HEADER_H: f32 = 32.0;
const OV_ROW_H: f32 = 68.0;
// 行内分带（相对行左边界 / 行顶），两带 y 区间不相交：
//   Band A  y+8..+42  头像、名称、推荐徽章、状态徽章、剩余天数
//   Band B  y+46..+64 三列配额单元（标签 + 右对齐数值 + 进度条）。
// 列位置由 table_geometry 按列表宽度计算，设计基准见该函数。
const OV_AVATAR_SIZE: f32 = 32.0;
const OV_QUOTA_GAP: f32 = 8.0;
const OV_QUOTA_LABEL_PT: f32 = 10.0 * 4.0 / 3.0;
const OV_QUOTA_LABEL_Y: f32 = 46.0;
const OV_QUOTA_LABEL_H: f32 = 12.0;
const OV_QUOTA_BAR_Y: f32 = 60.0;
const OV_BAR_H: f32 = 4.0;
const OV_CARD_H: f32 = 150.0;
const OV_CARD_GAP: f32 = 16.0;
const OV_TITLE_PT: f32 = 18.0 * 4.0 / 3.0;
// 侧栏
const BRAND_TITLE_PT: f32 = 15.0 * 4.0 / 3.0;
const BRAND_DIVIDER_Y: f32 = 70.0;
const OVERVIEW_LIMITED_BG: Color32 = Color32::from_rgb(0x1B, 0x14, 0x17);

fn name_id() -> Id {
    Id::unique("form_name")
}

fn key_id() -> Id {
    Id::unique("form_key")
}

/// 表单与删除确认的即时结果，绘制结束后统一应用到 `App`。
enum Action {
    Save,
    Cancel,
    OpenAdd,
    OpenEdit,
    Refresh,
    Copy,
    ToggleReveal,
    ToggleShowKeyForm,
    OpenAccount(u64),
    ShowOverview,
    TogglePopup,
    AskDelete,
    ConfirmDelete,
    CloseDelete,
}

pub fn apply_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.window_fill = CARD;
    visuals.extreme_bg_color = INPUT_BG;
    visuals.faint_bg_color = CARD;
    visuals.override_text_color = Some(TEXT);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.weak_bg_fill = BUTTON;
    visuals.widgets.hovered.weak_bg_fill = BUTTON_HOVER;
    visuals.widgets.active.weak_bg_fill = BUTTON_PRESSED;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0x2F, 0x81, 0xF7, 80);
    visuals.selection.stroke = Stroke::new(1.0, TEXT);
    visuals.text_cursor.stroke = Stroke::new(1.5, TEXT);
    ctx.set_visuals(visuals);
    ctx.options_mut(|options| options.zoom_with_keyboard = false);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::ZERO;
        style.spacing.button_padding = Vec2::ZERO;
    });
}

pub fn show(app: &mut App, ui: &mut Ui) {
    ui.painter().rect_filled(ui.max_rect(), 0.0, BG);
    let mut action = None;

    sidebar(app, ui, &mut action);
    match app.view {
        View::Dashboard => dashboard(app, ui, &mut action),
        View::Overview => overview(app, ui, &mut action),
        View::Form => form(app, ui, &mut action),
    }

    if app.confirm_delete {
        delete_modal(app, ui, &mut action);
    }

    apply(app, action);
}

fn apply(app: &mut App, action: Option<Action>) {
    match action {
        None => {}
        Some(Action::Save) => app.save_form(),
        Some(Action::Cancel) => app.cancel_form(),
        Some(Action::OpenAdd) => app.open_form(FormMode::Add),
        Some(Action::OpenEdit) => {
            if let Some(id) = app.selected {
                app.open_form(FormMode::Edit(id));
            }
        }
        Some(Action::Refresh) => app.start_cycle(true),
        Some(Action::Copy) => app.copy_key(),
        Some(Action::ToggleReveal) => app.show_key = !app.show_key,
        Some(Action::ToggleShowKeyForm) => app.show_key_form = !app.show_key_form,
        Some(Action::OpenAccount(id)) => app.open_account(id),
        Some(Action::ShowOverview) => app.open_overview(),
        Some(Action::TogglePopup) => app.toggle_popup(),
        Some(Action::AskDelete) => app.confirm_delete = true,
        Some(Action::ConfirmDelete) => {
            app.confirm_delete = false;
            app.delete_account();
        }
        Some(Action::CloseDelete) => app.confirm_delete = false,
    }
}

// ---- 几何与文本 --------------------------------------------------------

fn origin(ui: &Ui) -> Pos2 {
    ui.max_rect().min
}

fn rect(ui: &Ui, x: f32, y: f32, width: f32, height: f32) -> egui::Rect {
    egui::Rect::from_min_size(origin(ui) + Vec2::new(x, y), Vec2::new(width, height))
}

// ---- 响应式几何 --------------------------------------------------------
//
// 所有坐标都是逻辑点。纯函数只接收窗口尺寸，便于在固定断点上单测；
// 绘制函数通过 content_rect / right_edge 取同一套几何，不再硬编码右边界。

const CONTENT_LEFT: f32 = 248.0;
const PAGE_MARGIN: f32 = 20.0;
const STATUS_BAR_FROM_BOTTOM: f32 = 52.0;
const SIDEBAR_LEFT: f32 = 20.0;
const SIDEBAR_W: f32 = 208.0;
const SIDEBAR_INNER_LEFT: f32 = 32.0;
const SIDEBAR_INNER_W: f32 = 184.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct ContentGeometry {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl ContentGeometry {
    fn right(self) -> f32 {
        self.left + self.width
    }

}

fn content_geometry(window: Vec2) -> ContentGeometry {
    let left = CONTENT_LEFT;
    let top = PAGE_MARGIN;
    let right = (window.x - PAGE_MARGIN).max(left + 320.0);
    let bottom = (window.y - PAGE_MARGIN).max(top + 240.0);
    ContentGeometry {
        left,
        top,
        width: right - left,
        height: bottom - top,
    }
}

/// 内容列在窗口局部坐标中的矩形（与 `rect()` 使用同一坐标系）。
fn content_rect(ui: &Ui) -> egui::Rect {
    let geometry = content_geometry(ui.max_rect().size());
    egui::Rect::from_min_size(
        Pos2::new(geometry.left, geometry.top),
        Vec2::new(geometry.width, geometry.height),
    )
}

fn content_width(ui: &Ui) -> f32 {
    content_geometry(ui.max_rect().size()).width
}

fn right_edge(ui: &Ui) -> f32 {
    content_geometry(ui.max_rect().size()).right()
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SidebarGeometry {
    panel: (f32, f32, f32, f32),
    list: (f32, f32, f32, f32),
    add: (f32, f32, f32, f32),
    toggle: (f32, f32, f32, f32),
}

fn sidebar_geometry(window: Vec2) -> SidebarGeometry {
    let panel = (
        SIDEBAR_LEFT,
        PAGE_MARGIN,
        SIDEBAR_W,
        (window.y - PAGE_MARGIN * 2.0).max(0.0),
    );
    let toggle = (
        SIDEBAR_INNER_LEFT,
        (window.y - PAGE_MARGIN - 32.0).max(PAGE_MARGIN),
        SIDEBAR_INNER_W,
        32.0,
    );
    let add = (
        SIDEBAR_INNER_LEFT,
        (toggle.1 - 8.0 - 38.0).max(PAGE_MARGIN),
        SIDEBAR_INNER_W,
        38.0,
    );
    let list_top = 142.0;
    let list_bottom = (add.1 - 10.0).max(list_top + 40.0);
    let list = (
        SIDEBAR_INNER_LEFT,
        list_top,
        SIDEBAR_INNER_W,
        list_bottom - list_top,
    );
    SidebarGeometry {
        panel,
        list,
        add,
        toggle,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DashboardGeometry {
    header_y: f32,
    plan_y: f32,
    plan_h: f32,
    quota_y: f32,
    quota_h: f32,
    key_y: f32,
    key_h: f32,
    status_top: f32,
}

fn dashboard_geometry(window: Vec2) -> DashboardGeometry {
    let content = content_geometry(window);
    DashboardGeometry {
        header_y: content.top,
        plan_y: 84.0,
        plan_h: 100.0,
        quota_y: 196.0,
        quota_h: 240.0,
        key_y: 448.0,
        key_h: 76.0,
        status_top: window.y - STATUS_BAR_FROM_BOTTOM,
    }
}

/// 套餐卡内的左右分栏：设计基准 272pt 在 492pt 卡片上约等于 55%，
/// 随窗口放宽到 200..320 之间，避免数字区或日期区被挤没。
fn plan_split(card_width: f32) -> f32 {
    (card_width * 0.55).clamp(200.0, 320.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct OverviewGeometry {
    content: ContentGeometry,
    kpi: [(f32, f32, f32, f32); 4],
    toolbar_y: f32,
    row2_y: f32,
    search: (f32, f32, f32, f32),
    sort: (f32, f32, f32, f32),
    list: (f32, f32, f32, f32),
    status_top: f32,
}

fn overview_geometry(window: Vec2) -> OverviewGeometry {
    let content = content_geometry(window);
    let cell_w = ((content.width - OV_KPI_GAP_X) / 2.0).max(0.0);
    let second_x = content.left + cell_w + OV_KPI_GAP_X;
    let second_y = OV_KPI_TOP + OV_KPI_H + OV_KPI_GAP_Y;
    let kpi = [
        (content.left, OV_KPI_TOP, cell_w, OV_KPI_H),
        (second_x, OV_KPI_TOP, cell_w, OV_KPI_H),
        (content.left, second_y, cell_w, OV_KPI_H),
        (second_x, second_y, cell_w, OV_KPI_H),
    ];

    let toolbar_y = OV_TOOLBAR_TOP;
    let row2_y = toolbar_y + OV_TOOLBAR_H + OV_TOOLBAR_GAP;
    let sort_w = 240.0;
    let sort_x = (content.right() - sort_w).max(content.left);
    let sort = (sort_x, row2_y, (content.right() - sort_x).max(0.0), OV_TOOLBAR_H);
    let search_w = sort_w.min((sort_x - content.left - 12.0).max(120.0));
    let search = (content.left, row2_y, search_w, OV_TOOLBAR_H);

    let list_top = row2_y + OV_TOOLBAR_H + 12.0;
    let list_bottom = (window.y - 60.0).max(list_top + 80.0);
    let list = (content.left, list_top, content.width, list_bottom - list_top);

    OverviewGeometry {
        content,
        kpi,
        toolbar_y,
        row2_y,
        search,
        sort,
        list,
        status_top: window.y - STATUS_BAR_FROM_BOTTOM,
    }
}

/// 表格列几何，坐标相对列表左边界。以 492pt 设计稿为基准按比例展开：
/// 头像与名称固定起点，状态列贴住天数左侧，三列配额均分剩余宽度，
/// 右侧统一保留 16pt。
#[derive(Clone, Copy, Debug, PartialEq)]
struct TableGeometry {
    row_width: f32,
    avatar_x: f32,
    name_x: f32,
    name_w: f32,
    badge_x: f32,
    status_x: f32,
    status_w: f32,
    days_right: f32,
    days_w: f32,
    quota_x: [f32; 3],
    quota_w: f32,
    header_line_w: f32,
}

fn table_geometry(width: f32) -> TableGeometry {
    let right = (width - 16.0).max(0.0);
    let days_w = 100.0_f32.min((right * 0.5).max(0.0));
    let days_left = right - days_w;
    let status_w = 96.0_f32.min((days_left * 0.4).max(0.0));
    let status_x = (days_left - 12.0 - status_w).max(56.0);
    let badge_x = (status_x - 12.0 - 40.0).max(56.0);
    let name_x = 56.0;
    let name_w = (badge_x - 8.0 - name_x).max(0.0);
    let quota_right = days_left - 12.0;
    let quota_w = ((quota_right - 14.0 - 24.0) / 3.0).max(0.0);
    let quota_x = [
        14.0,
        14.0 + quota_w + 12.0,
        14.0 + (quota_w + 12.0) * 2.0,
    ];
    TableGeometry {
        row_width: (width - 2.0).max(0.0),
        avatar_x: 14.0,
        name_x,
        name_w,
        badge_x,
        status_x,
        status_w,
        days_right: right,
        days_w,
        quota_x,
        quota_w,
        header_line_w: (width - 2.0).max(0.0),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct CardGridGeometry {
    card_w: f32,
    card_h: f32,
    gap: f32,
}

fn card_grid_geometry(width: f32) -> CardGridGeometry {
    CardGridGeometry {
        card_w: ((width - OV_CARD_GAP) / 2.0).max(0.0),
        card_h: OV_CARD_H,
        gap: OV_CARD_GAP,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FormGeometry {
    content: ContentGeometry,
    key_w: f32,
    show: (f32, f32, f32, f32),
    save_w: f32,
    cancel: (f32, f32, f32, f32),
}

fn form_geometry(window: Vec2) -> FormGeometry {
    let content = content_geometry(window);
    let show_w = 56.0;
    let show_x = content.right() - show_w;
    let key_w = (show_x - 8.0 - content.left).max(80.0);
    let gap = 12.0;
    let save_w = ((content.width - gap) / 2.0).max(60.0);
    let cancel_x = content.left + save_w + gap;
    let cancel_w = (content.right() - cancel_x).max(60.0);
    FormGeometry {
        content,
        key_w,
        show: (show_x, 196.0, show_w, 38.0),
        save_w,
        cancel: (cancel_x, 392.0, cancel_w, 40.0),
    }
}

fn card(ui: &Ui, bounds: egui::Rect) {
    ui.painter()
        .rect(bounds, 10.0, CARD, Stroke::new(1.0, BORDER), StrokeKind::Inside);
}

/// 单行文本，超出宽度时用省略号截断。
fn trunc(ui: &Ui, bounds: egui::Rect, align: Align2, text: &str, font: FontId, color: Color32) {
    trunc_at(ui.painter(), bounds, align, text, font, color);
}

fn trunc_at(
    painter: &egui::Painter,
    bounds: egui::Rect,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) {
    if text.is_empty() || bounds.width() <= 0.0 {
        return;
    }
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap = TextWrapping {
        max_width: bounds.width(),
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = painter.layout_job(job);
    let size = galley.size();
    let x = match align.x() {
        Align::Min => bounds.left(),
        Align::Center => bounds.center().x - size.x * 0.5,
        Align::Max => bounds.right() - size.x,
    };
    painter.galley(Pos2::new(x, bounds.center().y - size.y * 0.5), galley, color);
}

fn plain(ui: &Ui, center: Pos2, align: Align2, text: &str, font: FontId, color: Color32) {
    if !text.is_empty() {
        ui.painter().text(center, align, text, font, color);
    }
}

fn wrapped(ui: &Ui, bounds: egui::Rect, text: &str, font: FontId, color: Color32, max_rows: usize) {
    if text.is_empty() {
        return;
    }
    let mut job = LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap = TextWrapping {
        max_width: bounds.width(),
        max_rows,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(bounds.min, galley, color);
}

fn measure(ui: &Ui, text: &str, font: FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, TEXT)
        .size()
        .x
}

// ---- 控件 --------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonKind {
    Primary,
    Secondary,
    DangerText,
}

fn button(
    ui: &mut Ui,
    bounds: egui::Rect,
    id: Id,
    caption: &str,
    kind: ButtonKind,
    enabled: bool,
) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(bounds, id, sense);
    if enabled {
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, caption));
    }
    let hovered = enabled && response.hovered();
    let pressed = enabled && response.is_pointer_button_down_on();
    let focused = enabled && response.has_focus();

    let (fill, text_color, stroke) = match kind {
        ButtonKind::Primary => (
            if !enabled {
                BUTTON
            } else if pressed {
                ACCENT_PRESSED
            } else if hovered {
                ACCENT_HOVER
            } else {
                ACCENT
            },
            if enabled { DARK_TEXT } else { MUTED },
            Stroke::NONE,
        ),
        ButtonKind::Secondary => (
            if !enabled {
                BUTTON
            } else if pressed {
                BUTTON_PRESSED
            } else if hovered {
                BUTTON_HOVER
            } else {
                BUTTON
            },
            if enabled { TEXT } else { MUTED },
            Stroke::new(1.0, BORDER),
        ),
        ButtonKind::DangerText => (
            if !enabled {
                BG
            } else if pressed {
                PILL_DANGER_BG
            } else if hovered {
                DANGER_HOVER_BG
            } else {
                BG
            },
            if enabled { DANGER } else { MUTED },
            Stroke::NONE,
        ),
    };

    ui.painter()
        .rect(bounds, 6.0, fill, stroke, StrokeKind::Inside);
    if focused {
        let focus_color = if kind == ButtonKind::Primary {
            DARK_TEXT
        } else {
            ACCENT
        };
        ui.painter().rect(
            bounds.shrink(3.0),
            4.0,
            Color32::TRANSPARENT,
            Stroke::new(1.0, focus_color),
            StrokeKind::Inside,
        );
    }
    plain(
        ui,
        bounds.center(),
        Align2::CENTER_CENTER,
        caption,
        FontId::proportional(BODY_PT),
        text_color,
    );

    let mut activated = enabled && response.clicked();
    if focused && ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space)) {
        activated = true;
    }
    activated
}

fn text_field(
    ui: &mut Ui,
    frame: egui::Rect,
    inner: egui::Rect,
    id: Id,
    text: &mut String,
    password: bool,
) -> Response {
    let focused = ui.ctx().memory(|memory| memory.has_focus(id));
    let border = if focused { ACCENT } else { BORDER };
    ui.painter().rect(
        frame,
        8.0,
        INPUT_BG,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );
    ui.put(
        inner,
        TextEdit::singleline(text)
            .id(id)
            .frame(Frame::NONE)
            .margin(Margin::symmetric(0, 4))
            .font(FontId::proportional(BODY_PT))
            .text_color(TEXT)
            .password(password)
            .desired_width(inner.width()),
    )
}

// ---- 侧栏 --------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusKind {
    Ok,
    Warning,
    Danger,
    Accent,
    Gray,
}

fn status_color(kind: StatusKind) -> Color32 {
    match kind {
        StatusKind::Ok => SUCCESS,
        StatusKind::Warning => WARNING,
        StatusKind::Danger => DANGER,
        StatusKind::Accent => ACCENT,
        StatusKind::Gray => MUTED,
    }
}

fn pill_background(kind: StatusKind) -> Color32 {
    match kind {
        StatusKind::Ok => PILL_SUCCESS_BG,
        StatusKind::Warning => PILL_WARNING_BG,
        StatusKind::Danger => PILL_DANGER_BG,
        StatusKind::Accent => PILL_ACCENT_BG,
        StatusKind::Gray => PILL_GRAY_BG,
    }
}

fn aggregate_kind(usage: &crate::usage::Usage) -> StatusKind {
    match usage::aggregate_status(usage) {
        usage::AggStatus::Limited => StatusKind::Danger,
        usage::AggStatus::High => StatusKind::Warning,
        usage::AggStatus::Ok => StatusKind::Ok,
    }
}

/// 头部 pill 文案与颜色；缓存刷新中显示“获取中”。
fn account_status(account: &crate::app::Account) -> (StatusKind, &'static str) {
    let kind = if account.usage.is_none() {
        if account.fetching {
            StatusKind::Accent
        } else if account.error.is_some() {
            StatusKind::Danger
        } else {
            StatusKind::Gray
        }
    } else if account.error.is_some() {
        StatusKind::Danger
    } else if account.from_cache && account.fetching {
        StatusKind::Accent
    } else {
        aggregate_kind(account.usage.as_ref().expect("usage checked"))
    };

    let text = if account.usage.is_some()
        && account.from_cache
        && account.fetching
        && account.error.is_none()
    {
        "获取中"
    } else {
        usage::status_text(
            account.usage.as_ref(),
            account.error.as_deref(),
            account.fetching,
        )
    };
    (kind, text)
}

/// 限流定义：有错误（401/网络/解析）或任一窗口已限流/100%，即为 limited。
fn is_limited(account: &Account) -> bool {
    if account.error.is_some() {
        return true;
    }
    account
        .usage
        .as_ref()
        .is_some_and(|usage| usage::aggregate_status(usage) == usage::AggStatus::Limited)
}

/// 综合余量 = 三项剩余百分比最小值；无 usage 返回 None。
fn min_remaining(account: &Account) -> Option<u8> {
    let usage = account.usage.as_ref()?;
    Some(
        usage::remaining_percent(&usage.rolling)
            .min(usage::remaining_percent(&usage.weekly))
            .min(usage::remaining_percent(&usage.monthly)),
    )
}

fn healthy_count(app: &App) -> (usize, usize) {
    let limited = app.accounts.iter().filter(|account| is_limited(account)).count();
    (app.accounts.len() - limited, limited)
}

fn best_account_index(app: &App) -> Option<usize> {
    let mut best: Option<(usize, u8)> = None;
    for (index, account) in app.accounts.iter().enumerate() {
        if is_limited(account) {
            continue;
        }
        let Some(remaining) = min_remaining(account) else {
            continue;
        };
        if best.map_or(true, |(_, current)| remaining > current) {
            best = Some((index, remaining));
        }
    }
    best.map(|(index, _)| index)
}

fn average_remaining(app: &App) -> Option<(u8, u8)> {
    let mut monthly_sum = 0u64;
    let mut rolling_sum = 0u64;
    let mut count = 0u64;
    for account in &app.accounts {
        if is_limited(account) {
            continue;
        }
        let Some(usage) = account.usage.as_ref() else {
            continue;
        };
        monthly_sum += usage::remaining_percent(&usage.monthly) as u64;
        rolling_sum += usage::remaining_percent(&usage.rolling) as u64;
        count += 1;
    }
    if count == 0 {
        return None;
    }
    let average = |sum: u64| ((sum + count / 2) / count) as u8;
    Some((average(monthly_sum), average(rolling_sum)))
}

fn soonest_reset(app: &App, now: chrono::DateTime<Utc>) -> Option<usize> {
    let mut best: Option<(usize, i64)> = None;
    for (index, account) in app.accounts.iter().enumerate() {
        let Some(usage) = account.usage.as_ref() else {
            continue;
        };
        let days = usage::days_left(usage.monthly.resets_at, now);
        if best.map_or(true, |(_, current)| days < current) {
            best = Some((index, days));
        }
    }
    best.map(|(index, _)| index)
}

fn account_days_key(account: &Account) -> Option<i64> {
    account
        .usage
        .as_ref()
        .map(|usage| usage::days_left(usage.monthly.resets_at, Utc::now()))
}

/// 列表内容指纹：筛选 / 排序 / 搜索词的组合。工具条在同一帧绘制在列表之前，
/// 因此比较本帧前后的指纹即可知道内容是否变化，无需额外状态字段。
fn list_content_fingerprint(app: &App) -> (OverviewFilter, OverviewSort, u64) {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    app.overview_search.hash(&mut hasher);
    (app.overview_filter, app.overview_sort, hasher.finish())
}

/// 过滤 → 搜索 → 排序，返回账户索引。稳定排序，平手保持配置顺序。
fn visible_accounts(app: &App) -> Vec<usize> {
    let search = app.overview_search.trim().to_lowercase();
    let mut indices: Vec<usize> = app
        .accounts
        .iter()
        .enumerate()
        .filter(|(_, account)| match app.overview_filter {
            OverviewFilter::All => true,
            OverviewFilter::Healthy => !is_limited(account),
            OverviewFilter::Limited => is_limited(account),
        })
        .filter(|(_, account)| {
            search.is_empty() || account.name.to_lowercase().contains(&search)
        })
        .map(|(index, _)| index)
        .collect();

    match app.overview_sort {
        OverviewSort::Default => {}
        OverviewSort::HealthDesc => indices.sort_by(|&a, &b| {
            min_remaining(&app.accounts[b]).cmp(&min_remaining(&app.accounts[a]))
        }),
        OverviewSort::DaysAsc => indices.sort_by(|&a, &b| {
            let (a, b) = (account_days_key(&app.accounts[a]), account_days_key(&app.accounts[b]));
            match (a, b) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }
        }),
        OverviewSort::DaysDesc => indices.sort_by(|&a, &b| {
            let (a, b) = (account_days_key(&app.accounts[a]), account_days_key(&app.accounts[b]));
            match (a, b) {
                (Some(x), Some(y)) => y.cmp(&x),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            }
        }),
    }
    indices
}

/// 行内「说明」文案：错误 → 无数据 → 已用尽窗口 → 最低余量。
fn row_note(account: &Account) -> String {
    if let Some(error) = account.error.as_ref() {
        return error.clone();
    }
    let Some(usage) = account.usage.as_ref() else {
        return if account.fetching {
            "正在获取用量…".to_string()
        } else {
            "等待数据".to_string()
        };
    };
    for (label, meter) in [
        ("月度配额", &usage.monthly),
        ("每周配额", &usage.weekly),
        ("5 小时配额", &usage.rolling),
    ] {
        if meter.status == usage::MeterStatus::RateLimited || meter.percent >= 100.0 {
            return format!("{label}已用尽");
        }
    }
    match min_remaining(account) {
        Some(remaining) => format!("最低余量 {remaining}%"),
        None => "等待数据".to_string(),
    }
}

fn sort_label(sort: OverviewSort) -> &'static str {
    match sort {
        OverviewSort::Default => "默认排序",
        OverviewSort::HealthDesc => "按综合余量降序",
        OverviewSort::DaysAsc => "按剩余天数升序",
        OverviewSort::DaysDesc => "按剩余天数降序",
    }
}

fn sidebar(app: &mut App, ui: &mut Ui, action: &mut Option<Action>) {
    let geometry = sidebar_geometry(ui.max_rect().size());
    let panel = rect(
        ui,
        geometry.panel.0,
        geometry.panel.1,
        geometry.panel.2,
        geometry.panel.3,
    );
    ui.painter().rect(
        panel,
        10.0,
        SIDEBAR,
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );

    draw_logo(ui, rect(ui, 36.0, 30.0, 24.0, 24.0));
    trunc(
        ui,
        rect(ui, 68.0, 30.0, 148.0, 20.0),
        Align2::LEFT_CENTER,
        "OpenCode Go",
        FontId::proportional(BRAND_TITLE_PT),
        TEXT,
    );
    trunc(
        ui,
        rect(ui, 68.0, 52.0, 148.0, 14.0),
        Align2::LEFT_CENTER,
        "多账户配额与限流监控",
        FontId::proportional(SMALL_PT),
        MUTED,
    );
    let panel_origin = origin(ui);
    ui.painter().line_segment(
        [
            panel_origin + Vec2::new(32.0, BRAND_DIVIDER_Y),
            panel_origin + Vec2::new(216.0, BRAND_DIVIDER_Y),
        ],
        Stroke::new(1.0, BORDER),
    );

    let interactive = matches!(app.view, View::Dashboard | View::Overview);
    let overview_visible = app.accounts.len() > 1;
    let (healthy, _) = healthy_count(app);
    if overview_visible {
        let row = rect(ui, 32.0, 80.0, 184.0, 40.0);
        let response = ui.interact(
            row,
            Id::unique("overview_row"),
            if interactive {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        if interactive {
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "总览"));
        }
        let selected = app.view == View::Overview;
        if selected {
            ui.painter().rect_filled(row, 6.0, SELECTED);
            ui.painter().rect_filled(
                egui::Rect::from_min_size(row.min, Vec2::new(3.0, row.height())),
                0.0,
                ACCENT,
            );
        } else if response.hovered() {
            ui.painter().rect_filled(row, 6.0, ROW_HOVER);
        }
        grid_glyph(
            ui.painter(),
            Pos2::new(row.left() + 14.0, row.center().y),
            if selected { ACCENT } else { MUTED },
        );
        trunc(
            ui,
            egui::Rect::from_min_size(
                Pos2::new(row.left() + 32.0, row.top()),
                Vec2::new(row.width() - 72.0, row.height()),
            ),
            Align2::LEFT_CENTER,
            "总览",
            FontId::proportional(BODY_PT),
            if selected { TEXT } else { MUTED },
        );
        let counter = format!("{healthy}/{}", app.accounts.len());
        trunc(
            ui,
            egui::Rect::from_min_size(
                Pos2::new(row.left() + 32.0, row.top()),
                Vec2::new(row.width() - 42.0, row.height()),
            ),
            Align2::RIGHT_CENTER,
            &counter,
            FontId::monospace(CARD_TITLE_PT),
            MUTED,
        );
        if interactive && response.clicked() {
            *action = Some(Action::ShowOverview);
        }
    }

    trunc(
        ui,
        rect(ui, 36.0, 128.0, 184.0, 14.0),
        Align2::LEFT_CENTER,
        "已监控账户",
        FontId::proportional(SMALL_PT),
        MUTED,
    );

    let list = rect(
        ui,
        geometry.list.0,
        geometry.list.1,
        geometry.list.2,
        geometry.list.3,
    );
    if app.accounts.is_empty() {
        let center = list.center();
        plain(
            ui,
            center - Vec2::new(0.0, 10.0),
            Align2::CENTER_CENTER,
            "还没有账户",
            FontId::proportional(BODY_PT),
            MUTED,
        );
        plain(
            ui,
            center + Vec2::new(0.0, 12.0),
            Align2::CENTER_CENTER,
            "点击下方添加",
            FontId::proportional(SMALL_PT),
            MUTED,
        );
    } else {
        let content_height = app.accounts.len() as f32 * ROW_PITCH - 4.0;
        let max_scroll = (content_height - list.height()).max(0.0);
        if ui.rect_contains_pointer(list) {
            let delta = ui.input(|i| i.smooth_scroll_delta.y);
            if delta != 0.0 {
                app.sidebar_scroll -= delta;
            }
        }
        app.sidebar_scroll = app.sidebar_scroll.clamp(0.0, max_scroll);

        let painter = ui.painter().with_clip_rect(list);
        for (index, account) in app.accounts.iter().enumerate() {
            let top = list.top() + index as f32 * ROW_PITCH - app.sidebar_scroll;
            let row = egui::Rect::from_min_size(
                Pos2::new(list.left(), top),
                Vec2::new(list.width(), ROW_HEIGHT),
            );
            if row.bottom() < list.top() || row.top() > list.bottom() {
                continue;
            }

            let sense = if interactive { Sense::click() } else { Sense::hover() };
            let response = ui.interact(
                row.intersect(list),
                Id::unique(("account_row", account.id)),
                sense,
            );
            if interactive {
                response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &account.name));
            }

            let selected = app.selected == Some(account.id);
            if selected {
                painter.rect_filled(row, 6.0, SELECTED);
                painter.rect_filled(
                    egui::Rect::from_min_size(row.min, Vec2::new(3.0, row.height())),
                    0.0,
                    ACCENT,
                );
            } else if response.hovered() {
                painter.rect_filled(row, 6.0, ROW_HOVER);
            }

            let name_width = (row.width() - 94.0).max(20.0);
            trunc_at(
                &painter,
                egui::Rect::from_min_size(
                    Pos2::new(row.left() + 10.0, row.top()),
                    Vec2::new(name_width, row.height()),
                ),
                Align2::LEFT_CENTER,
                &account.name,
                FontId::proportional(BODY_PT),
                TEXT,
            );

            let remaining = match (account.usage.is_some(), min_remaining(account)) {
                (true, Some(0)) => "已用尽".to_string(),
                (true, Some(value)) => format!("{value}%"),
                _ => "—".to_string(),
            };
            trunc_at(
                &painter,
                egui::Rect::from_min_size(
                    Pos2::new(row.right() - 76.0, row.top()),
                    Vec2::new(48.0, row.height()),
                ),
                Align2::RIGHT_CENTER,
                &remaining,
                FontId::monospace(CARD_TITLE_PT),
                MUTED,
            );

            let (kind, _) = account_status(account);
            painter.circle_filled(
                Pos2::new(row.right() - 16.0, row.center().y),
                4.0,
                status_color(kind),
            );

            if interactive && response.clicked() {
                *action = Some(Action::OpenAccount(account.id));
            }
        }
    }

    let add_bounds = rect(
        ui,
        geometry.add.0,
        geometry.add.1,
        geometry.add.2,
        geometry.add.3,
    );
    let add_enabled = app.view == View::Dashboard;
    let add_response = ui.interact(
        add_bounds,
        Id::unique("add_account"),
        if add_enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if add_enabled {
        add_response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "+ 添加账户"));
    }
    let add_fill = if add_enabled && add_response.hovered() {
        ROW_HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect(
        add_bounds,
        6.0,
        add_fill,
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );
    plain(
        ui,
        add_bounds.center(),
        Align2::CENTER_CENTER,
        "+ 添加账户",
        FontId::proportional(BODY_PT),
        if add_enabled { TEXT } else { MUTED },
    );
    if add_enabled && add_response.clicked() {
        *action = Some(Action::OpenAdd);
    }

    let toggle_bounds = rect(
        ui,
        geometry.toggle.0,
        geometry.toggle.1,
        geometry.toggle.2,
        geometry.toggle.3,
    );
    if button(
        ui,
        toggle_bounds,
        Id::unique("toggle_popup"),
        if app.popup_open {
            "关闭悬浮窗"
        } else {
            "悬浮总览"
        },
        ButtonKind::Secondary,
        true,
    ) {
        *action = Some(Action::TogglePopup);
    }
}

/// 侧栏 24×24 品牌标记，几何取自 `assets/logo-spec.md` §3/§5。
fn draw_logo(ui: &Ui, bounds: egui::Rect) {
    let painter = ui.painter();
    let scale = bounds.width() / 24.0;
    let at = |x: f32, y: f32| bounds.min + Vec2::new(x * scale, y * scale);
    let center = bounds.center();

    painter.rect(
        bounds,
        5.0 * scale,
        BORDER,
        Stroke::NONE,
        StrokeKind::Inside,
    );
    painter.rect(
        egui::Rect::from_min_size(at(1.0, 1.0), Vec2::splat(22.0 * scale)),
        4.0 * scale,
        CARD,
        Stroke::NONE,
        StrokeKind::Inside,
    );

    painter.circle_filled(center, 8.0 * scale, BORDER);
    painter.circle_filled(center, 6.0 * scale, CARD);

    let inner = 6.0 * scale;
    let outer = 8.0 * scale;
    let start = -FRAC_PI_2;
    let sweep = 234.0_f32.to_radians();
    let steps = 48;
    for step in 0..steps {
        let a0 = start + sweep * (step as f32 / steps as f32);
        let a1 = start + sweep * ((step + 1) as f32 / steps as f32);
        let point = |angle: f32, radius: f32| {
            center + Vec2::new(angle.cos(), angle.sin()) * radius
        };
        painter.add(Shape::convex_polygon(
            vec![
                point(a0, inner),
                point(a0, outer),
                point(a1, outer),
                point(a1, inner),
            ],
            ACCENT,
            Stroke::NONE,
        ));
    }
    painter.circle_filled(center, 2.0 * scale, ACCENT);
}

/// 侧栏总览行的 4 方块网格标记，尺寸与账户状态圆点一致（约 8 pt）。
fn grid_glyph(painter: &egui::Painter, center: Pos2, color: Color32) {
    let side = 3.6;
    let gap = 1.4;
    let offset = (side + gap) * 0.5;
    for dx in [-1.0_f32, 1.0] {
        for dy in [-1.0_f32, 1.0] {
            let min = center + Vec2::new(dx * offset - side * 0.5, dy * offset - side * 0.5);
            painter.rect_filled(egui::Rect::from_min_size(min, Vec2::splat(side)), 0.9, color);
        }
    }
}

/// 视图切换用的表格字形：三条横线 + 三个圆点。
fn list_glyph(painter: &egui::Painter, center: Pos2, color: Color32) {
    let span = 5.0;
    for row in [-1.0_f32, 0.0, 1.0] {
        let y = center.y + row * 3.0;
        painter.circle_filled(Pos2::new(center.x - 5.0, y), 0.9, color);
        painter.line_segment(
            [
                Pos2::new(center.x - 2.0, y),
                Pos2::new(center.x + span, y),
            ],
            Stroke::new(1.2, color),
        );
    }
}

// ---- Dashboard ---------------------------------------------------------

fn dashboard(app: &App, ui: &mut Ui, action: &mut Option<Action>) {
    let Some(account) = app.selected_account() else {
        return;
    };
    let now = Utc::now();
    let geometry = dashboard_geometry(ui.max_rect().size());
    let content = content_rect(ui);
    let left = content.left();
    let right = content.right();
    let header_y = geometry.header_y;

    let refresh = rect(ui, right - 52.0, header_y, 52.0, 30.0);
    let edit = rect(ui, right - 112.0, header_y, 52.0, 30.0);
    let mut title_right = right - 120.0;
    if app.overview_back && app.accounts.len() > 1 {
        let back = rect(ui, right - 232.0, header_y, 112.0, 30.0);
        title_right = right - 240.0;
        if button(
            ui,
            back,
            Id::unique("overview_back"),
            "← 返回总览",
            ButtonKind::Secondary,
            true,
        ) {
            *action = Some(Action::ShowOverview);
        }
    }

    trunc(
        ui,
        rect(
            ui,
            left,
            header_y,
            (title_right - left).max(0.0),
            30.0,
        ),
        Align2::LEFT_CENTER,
        &account.name,
        FontId::proportional(CONTENT_TITLE_PT),
        TEXT,
    );

    let any_key = app.accounts.iter().any(|account| account.key.is_some());
    if button(
        ui,
        refresh,
        Id::unique("refresh"),
        "刷新",
        ButtonKind::Secondary,
        !app.fetching_cycle && any_key,
    ) {
        *action = Some(Action::Refresh);
    }
    if button(
        ui,
        edit,
        Id::unique("edit_account"),
        "编辑",
        ButtonKind::Secondary,
        true,
    ) {
        *action = Some(Action::OpenEdit);
    }

    let (kind, label) = account_status(account);
    let pill_width = (measure(ui, label, FontId::proportional(SMALL_PT)) + 24.0).max(56.0);
    let pill = rect(ui, left, 54.0, pill_width, 22.0);
    ui.painter().rect_filled(pill, 11.0, pill_background(kind));
    plain(
        ui,
        pill.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(SMALL_PT),
        status_color(kind),
    );

    plan_card(
        ui,
        account,
        now,
        rect(ui, left, geometry.plan_y, content.width(), geometry.plan_h),
    );
    quota_card(
        ui,
        account,
        now,
        rect(ui, left, geometry.quota_y, content.width(), geometry.quota_h),
    );
    key_card(
        app,
        ui,
        account,
        rect(ui, left, geometry.key_y, content.width(), geometry.key_h),
        action,
    );
    status_bar(app, ui, action);
}

// ---- Overview ----------------------------------------------------------

/// 总览列表与悬浮总览共用的细滚动条：默认 BORDER 滑块在深色背景上几乎不可见，
/// 因此把轨道与滑块都改为实心颜色。
fn apply_thin_scroll_style(ui: &mut Ui) {
    let mut style = egui::style::ScrollStyle::thin();
    style.bar_width = 6.0;
    style.floating_width = 6.0;
    style.floating_allocated_width = 0.0;
    style.bar_inner_margin = 0.0;
    style.bar_outer_margin = 0.0;
    style.dormant_background_opacity = 1.0;
    style.active_background_opacity = 1.0;
    style.interact_background_opacity = 1.0;
    style.dormant_handle_opacity = 1.0;
    style.active_handle_opacity = 1.0;
    style.interact_handle_opacity = 1.0;
    ui.style_mut().spacing.scroll = style;
    ui.style_mut().visuals.extreme_bg_color = BORDER;
    ui.style_mut().visuals.widgets.inactive.bg_fill = MUTED;
    ui.style_mut().visuals.widgets.hovered.bg_fill = TEXT;
    ui.style_mut().visuals.widgets.active.bg_fill = TEXT;
}

fn overview(app: &mut App, ui: &mut Ui, action: &mut Option<Action>) {
    let now = Utc::now();
    let content_before = list_content_fingerprint(app);
    let (healthy, limited) = healthy_count(app);
    let total = app.accounts.len();
    let geometry = overview_geometry(ui.max_rect().size());
    let content_left = geometry.content.left;
    let content_right = right_edge(ui);
    let header_top = geometry.content.top;
    let small_font = FontId::proportional(CARD_TITLE_PT);

    // 4a 页头
    let title_font = FontId::proportional(OV_TITLE_PT);
    trunc(
        ui,
        rect(ui, content_left, header_top + 2.0, 220.0, 24.0),
        Align2::LEFT_CENTER,
        "账户用量总览",
        title_font.clone(),
        TEXT,
    );
    let pill_text = format!("{healthy} 个可用 · {limited} 个限流");
    let pill_x = (content_left + measure(ui, "账户用量总览", title_font) + 10.0)
        .min(content_left + 220.0);
    let refresh_left = content_right - 72.0;
    let pill_w = (measure(ui, &pill_text, small_font.clone()) + 20.0)
        .min((refresh_left - 8.0 - pill_x).max(40.0));
    let pill = rect(ui, pill_x, header_top + 4.0, pill_w, 20.0);
    let (pill_bg, pill_fg) = if limited == 0 {
        (PILL_SUCCESS_BG, SUCCESS)
    } else {
        (PILL_DANGER_BG, DANGER)
    };
    ui.painter().rect_filled(pill, 10.0, pill_bg);
    trunc_at(
        ui.painter(),
        pill,
        Align2::CENTER_CENTER,
        &pill_text,
        small_font.clone(),
        pill_fg,
    );
    trunc(
        ui,
        rect(ui, content_left, header_top + 28.0, geometry.content.width, 14.0),
        Align2::LEFT_CENTER,
        "集中对比各账户 5 小时、每周、月度配额余量与账期剩余天数",
        small_font,
        MUTED,
    );
    let any_key = app.accounts.iter().any(|account| account.key.is_some());
    if button(
        ui,
        rect(ui, refresh_left, header_top + 4.0, 72.0, 28.0),
        Id::unique("overview_refresh"),
        "立即刷新",
        ButtonKind::Secondary,
        !app.fetching_cycle && any_key,
    ) {
        *action = Some(Action::Refresh);
    }

    // 4b KPI 2×2
    for &(x, y, width, height) in &geometry.kpi {
        card(ui, rect(ui, x, y, width, height));
    }
    let kpi_cells: [egui::Rect; 4] = std::array::from_fn(|index| {
        let (x, y, width, height) = geometry.kpi[index];
        rect(ui, x, y, width, height)
    });

    kpi_text(
        ui,
        kpi_cells[0],
        "监控账户健康度",
        &format!("{healthy} / {total} 可用"),
        "",
    );
    // 手绘脚注与 `kpi_text` 的 foot 带共用 55..69，故字号与中心 y 保持一致。
    let foot_font = FontId::proportional(SMALL_PT);
    let ok_text = format!("● 正常 {healthy}");
    let foot_x = kpi_cells[0].left() + 12.0;
    let foot_y = kpi_cells[0].top() + 62.0;
    plain(
        ui,
        Pos2::new(foot_x, foot_y),
        Align2::LEFT_CENTER,
        &ok_text,
        foot_font.clone(),
        SUCCESS,
    );
    let ok_width = measure(ui, &ok_text, foot_font.clone());
    let limited_x = foot_x + ok_width + 12.0;
    trunc_at(
        &ui.painter(),
        egui::Rect::from_min_size(
            Pos2::new(limited_x, foot_y - 7.0),
            Vec2::new((kpi_cells[0].right() - 12.0 - limited_x).max(10.0), 14.0),
        ),
        Align2::LEFT_CENTER,
        &format!("● 已限流 {limited}"),
        foot_font,
        DANGER,
    );

    let best = best_account_index(app);
    let (best_value, best_foot) = match best {
        Some(index) => {
            let account = &app.accounts[index];
            let remaining = min_remaining(account).map_or(0, |value| value);
            (account.name.clone(), format!("最低余量 {remaining}%"))
        }
        None => ("暂无可用".to_string(), "全部账户已限流".to_string()),
    };
    kpi_text(
        ui,
        kpi_cells[1],
        "当前优先推荐",
        &best_value,
        &best_foot,
    );

    let (avg_value, avg_foot) = match average_remaining(app) {
        Some((monthly, rolling)) => (
            format!("{monthly}% 月度均值"),
            format!("5 小时均值 {rolling}%"),
        ),
        None => ("—".to_string(), "暂无数据".to_string()),
    };
    kpi_text(
        ui,
        kpi_cells[2],
        "可用池平均余量",
        &avg_value,
        &avg_foot,
    );

    let (reset_value, reset_foot) = match soonest_reset(app, now) {
        Some(index) => {
            let account = &app.accounts[index];
            let days = account
                .usage
                .as_ref()
                .map(|usage| usage::days_left(usage.monthly.resets_at, now))
                .unwrap_or(0);
            (format!("{days} 天后"), account.name.clone())
        }
        None => ("—".to_string(), "等待数据".to_string()),
    };
    kpi_text(
        ui,
        kpi_cells[3],
        "最近周期重置",
        &reset_value,
        &reset_foot,
    );

    // 4c 工具条
    let toolbar_y = geometry.toolbar_y;
    let filters = [
        (OverviewFilter::All, format!("全部 ({total})")),
        (OverviewFilter::Healthy, format!("正常可用 ({healthy})")),
        (OverviewFilter::Limited, format!("已限流 ({limited})")),
    ];
    let toggle_left = content_right - 56.0;
    let available_pills = (toggle_left - 8.0 - content_left).max(0.0);
    let mut widths: Vec<f32> = filters
        .iter()
        .map(|(_, label)| measure(ui, label, FontId::proportional(BODY_PT)) + 22.0)
        .collect();
    let total_width: f32 = widths.iter().sum::<f32>() + 6.0 * (filters.len() - 1) as f32;
    if total_width > available_pills && total_width > 0.0 {
        let scale = (available_pills / total_width).clamp(0.4, 1.0);
        for width in &mut widths {
            *width = (*width * scale).max(36.0);
        }
    }
    let mut pill_x = content_left;
    for (index, (filter, label)) in filters.iter().enumerate() {
        let width = widths[index];
        let bounds = rect(ui, pill_x, toolbar_y, width, OV_TOOLBAR_H);
        if filter_pill(
            ui,
            bounds,
            Id::unique(("ov_filter", index)),
            label,
            app.overview_filter == *filter,
        ) {
            app.overview_filter = *filter;
        }
        pill_x += width + 6.0;
    }

    let toggle = rect(ui, toggle_left, toolbar_y, 56.0, OV_TOOLBAR_H);
    let table_hit = egui::Rect::from_min_size(
        toggle.min + Vec2::new(0.0, 2.0),
        Vec2::new(26.0, 24.0),
    );
    let cards_hit = egui::Rect::from_min_size(
        toggle.min + Vec2::new(28.0, 2.0),
        Vec2::new(26.0, 24.0),
    );
    let table_selected = app.overview_layout == OverviewLayout::Table;
    for (hit, selected, id, is_table) in [
        (
            table_hit,
            table_selected,
            Id::unique("ov_view_table"),
            true,
        ),
        (
            cards_hit,
            !table_selected,
            Id::unique("ov_view_cards"),
            false,
        ),
    ] {
        let response = ui.interact(hit, id, Sense::click());
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                if is_table { "表格视图" } else { "卡片视图" },
            )
        });
        if selected {
            ui.painter().rect_filled(hit, 6.0, SELECTED);
        }
        let color = if selected { TEXT } else { MUTED };
        if is_table {
            list_glyph(ui.painter(), hit.center(), color);
        } else {
            grid_glyph(ui.painter(), hit.center(), color);
        }
        if response.clicked() {
            app.overview_layout = if is_table {
                OverviewLayout::Table
            } else {
                OverviewLayout::Cards
            };
        }
    }

    let (search_x, search_y, search_w, search_h) = geometry.search;
    let search_frame = rect(ui, search_x, search_y, search_w, search_h);
    let search_id = Id::unique("overview_search");
    let search_focused = ui.ctx().memory(|memory| memory.has_focus(search_id));
    ui.painter().rect(
        search_frame,
        6.0,
        INPUT_BG,
        Stroke::new(1.0, if search_focused { ACCENT } else { BORDER }),
        StrokeKind::Inside,
    );
    let search_inner_w = (search_w - 20.0).max(0.0);
    ui.put(
        egui::Rect::from_min_size(
            search_frame.min + Vec2::new(10.0, 2.0),
            Vec2::new(search_inner_w, 24.0),
        ),
        TextEdit::singleline(&mut app.overview_search)
            .id(search_id)
            .frame(Frame::NONE)
            .margin(Margin::symmetric(0, 4))
            .font(FontId::proportional(12.0 * 4.0 / 3.0))
            .text_color(TEXT)
            .hint_text("搜索账户名称…")
            .desired_width(search_inner_w),
    );

    let (sort_x, sort_y, sort_w, sort_h) = geometry.sort;
    let sort_rect = rect(ui, sort_x, sort_y, sort_w, sort_h);
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(sort_rect)
            .layout(egui::Layout::left_to_right(Align::Center)),
        |ui| {
            ui.spacing_mut().interact_size.y = OV_TOOLBAR_H;
            egui::ComboBox::from_id_salt("overview_sort")
                .width(sort_w)
                .selected_text(format!("排序：{}", sort_label(app.overview_sort)))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut app.overview_sort, OverviewSort::Default, "默认排序");
                    ui.selectable_value(
                        &mut app.overview_sort,
                        OverviewSort::HealthDesc,
                        "按综合余量降序",
                    );
                    ui.selectable_value(
                        &mut app.overview_sort,
                        OverviewSort::DaysAsc,
                        "按剩余天数升序",
                    );
                    ui.selectable_value(
                        &mut app.overview_sort,
                        OverviewSort::DaysDesc,
                        "按剩余天数降序",
                    );
                });
        },
    );

    // 4d / 4e 列表区
    // 表格与卡片各自一份滚动偏移（salt 不同），切换视图不再串位；
    // 本帧筛选/排序/搜索被改动时，当前视图的列表立即回到顶部。
    let content_changed = content_before != list_content_fingerprint(app);
    let visible = visible_accounts(app);
    let (list_x, list_y, list_w, list_h) = geometry.list;
    let list_rect = rect(ui, list_x, list_y, list_w, list_h);
    // 表格列头在 ScrollArea 之外固定绘制，滚动时不移走；
    // 滚动视口因而从列头下缘开始，卡片视图仍占满整个列表区。
    let is_table = matches!(app.overview_layout, OverviewLayout::Table);
    let view_rect = if is_table {
        egui::Rect::from_min_max(
            Pos2::new(list_rect.left(), list_rect.top() + OV_TABLE_HEADER_H),
            list_rect.max,
        )
    } else {
        list_rect
    };
    if visible.is_empty() {
        plain(
            ui,
            list_rect.center(),
            Align2::CENTER_CENTER,
            "没有符合筛选条件的账户",
            FontId::proportional(12.0 * 4.0 / 3.0),
            MUTED,
        );
    } else {
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(view_rect)
                .layout(egui::Layout::top_down(Align::Min)),
            |ui| {
                apply_thin_scroll_style(ui);

                let mut scroll = egui::ScrollArea::vertical()
                    .id_salt(match app.overview_layout {
                        OverviewLayout::Table => "overview_list_table",
                        OverviewLayout::Cards => "overview_list_cards",
                    })
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .auto_shrink([false, false]);
                if content_changed {
                    scroll = scroll.vertical_scroll_offset(0.0);
                }
                let output = scroll.show(ui, |ui| match app.overview_layout {
                    OverviewLayout::Table => {
                        table_view(app, ui, &visible, now, best, list_rect.width(), action)
                    }
                    OverviewLayout::Cards => {
                        cards_view(app, ui, &visible, now, best, list_rect.width(), action)
                    }
                });

                // 顶部渐隐：滚离顶部后，被固定列头截断的半行淡入背景，
                // 读作“上面还有内容”而不是渲染故障；offset 归零时 alpha 为 0，完全不可见。
                // 裁剪到 view_rect（列头下缘以下），永远压不到列头像素。
                let offset = output.state.clamped_offset().y;
                if offset > 0.0 {
                    let opacity = (offset / OV_TOP_FADE_H).clamp(0.0, 1.0);
                    let top_fade = egui::Rect::from_min_max(
                        view_rect.left_top(),
                        Pos2::new(
                            view_rect.right() - 6.0,
                            view_rect.top() + OV_TOP_FADE_H,
                        ),
                    );
                    ui.painter().with_clip_rect(view_rect).add(
                        egui::Shape::gradient_rect(
                            top_fade,
                            egui::Direction::TopDown,
                            [BG.gamma_multiply(opacity), Color32::TRANSPARENT],
                        ),
                    );
                }

                // 底部渐隐：内容仍有下移空间时，把被视口截断的半行淡入背景，
                // 读作“下面还有”；滚到底后 remaining 归零，渐隐自动消失。
                let remaining = output.content_size.y
                    - output.inner_rect.height()
                    - output.state.clamped_offset().y;
                if remaining > 0.5 {
                    let fade = egui::Rect::from_min_max(
                        Pos2::new(view_rect.left(), view_rect.bottom() - OV_FADE_H),
                        // 止于滚动条左缘（6pt），不遮挡滑块与轨道。
                        Pos2::new(view_rect.right() - 6.0, view_rect.bottom()),
                    );
                    // 越接近底部渐隐越淡，滚到底时彻底消失。
                    let opacity = (remaining / OV_FADE_H).clamp(0.0, 1.0);
                    ui.painter().with_clip_rect(view_rect).add(
                        egui::Shape::gradient_rect(
                            fade,
                            egui::Direction::BottomUp,
                            [BG.gamma_multiply(opacity), Color32::TRANSPARENT],
                        ),
                    );
                }
            },
        );
    }

    // 列头最后绘制，压在滚动内容之上：视口首行像素不会切到列头分隔线。
    if is_table {
        table_header(ui, list_rect.left(), list_rect.width());
    }

    status_bar(app, ui, action);
}

/// KPI 卡片内三段文本带：label / value / foot，互不相交。
fn kpi_text_bands(cell: egui::Rect) -> [egui::Rect; 3] {
    let width = (cell.width() - 24.0).max(0.0);
    [
        egui::Rect::from_min_size(
            Pos2::new(cell.left() + 12.0, cell.top() + 7.0),
            Vec2::new(width, 16.0),
        ),
        egui::Rect::from_min_size(
            Pos2::new(cell.left() + 12.0, cell.top() + 25.0),
            Vec2::new(width, 28.0),
        ),
        egui::Rect::from_min_size(
            Pos2::new(cell.left() + 12.0, cell.top() + 55.0),
            Vec2::new(width, 14.0),
        ),
    ]
}

fn kpi_text(ui: &Ui, cell: egui::Rect, label: &str, value: &str, foot: &str) {
    let [label_band, value_band, foot_band] = kpi_text_bands(cell);
    trunc(
        ui,
        label_band,
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(CARD_TITLE_PT),
        MUTED,
    );
    // 22pt：字形高度约 26，居中于 25..53 后落 26..52，与 label/foot 至少留 2pt。
    trunc(
        ui,
        value_band,
        Align2::LEFT_CENTER,
        value,
        FontId::proportional(22.0),
        TEXT,
    );
    trunc(
        ui,
        foot_band,
        Align2::LEFT_CENTER,
        foot,
        FontId::proportional(SMALL_PT),
        MUTED,
    );
}

fn filter_pill(ui: &mut Ui, bounds: egui::Rect, id: Id, label: &str, active: bool) -> bool {
    let response = ui.interact(bounds, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    if active {
        ui.painter().rect_filled(bounds, 7.0, SELECTED);
    }
    plain(
        ui,
        bounds.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(BODY_PT),
        if active { TEXT } else { MUTED },
    );
    response.clicked()
}

fn quota_bar(painter: &egui::Painter, bounds: egui::Rect, meter: Option<&Meter>) {
    painter.rect_filled(bounds, 2.0, BORDER);
    let Some(meter) = meter else {
        return;
    };
    let danger = meter.status == usage::MeterStatus::RateLimited || meter.percent >= 100.0;
    let percent = if danger {
        100
    } else {
        usage::remaining_percent(meter)
    };
    let width = bounds.width() * percent as f32 / 100.0;
    if width > 0.0 {
        let color = if danger { DANGER } else { severity_color(meter) };
        painter.rect_filled(
            egui::Rect::from_min_size(bounds.min, Vec2::new(width, bounds.height())),
            2.0,
            color,
        );
    }
}

/// 同一行内的「标签（左）+ 数值（右）」：数值按其自然宽度完整绘制，
/// 标签只在 `right - value_w - gap - left` 内截断，二者至少相隔 `gap`。
/// 保证 label_w + gap + value_w <= right - left，任何字号下都不重叠。
fn label_value_row(
    ui: &Ui,
    painter: &egui::Painter,
    left: f32,
    right: f32,
    y: f32,
    height: f32,
    label: &str,
    value: &str,
    value_color: Color32,
    gap: f32,
) {
    let value_font = FontId::monospace(CARD_TITLE_PT);
    let value_w = measure(ui, value, value_font.clone()).min((right - left).max(0.0));
    let label_w = (right - left - gap - value_w).max(0.0);
    trunc_at(
        painter,
        egui::Rect::from_min_size(Pos2::new(left, y), Vec2::new(label_w, height)),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(OV_QUOTA_LABEL_PT),
        MUTED,
    );
    trunc_at(
        painter,
        egui::Rect::from_min_size(
            Pos2::new(right - value_w, y),
            Vec2::new(value_w, height),
        ),
        Align2::RIGHT_CENTER,
        value,
        value_font,
        value_color,
    );
}

/// 表格列头：固定画在列表区顶部（`OV_LIST_TOP..+OV_TABLE_HEADER_H`），
/// 不进入 `ScrollArea`，因此任何滚动偏移下都保持可见。
fn table_header(ui: &Ui, left: f32, width: f32) {
    let top = OV_LIST_TOP;
    let geometry = table_geometry(width);
    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    let small = FontId::proportional(CARD_TITLE_PT);

    trunc_at(
        &painter,
        egui::Rect::from_min_size(
            Pos2::new(left + 14.0, top),
            Vec2::new(120.0, OV_TABLE_HEADER_H),
        ),
        Align2::LEFT_CENTER,
        "账户",
        small.clone(),
        MUTED,
    );
    trunc_at(
        &painter,
        egui::Rect::from_min_size(
            Pos2::new(left + geometry.status_x, top),
            Vec2::new(120.0, OV_TABLE_HEADER_H),
        ),
        Align2::LEFT_CENTER,
        "状态",
        small.clone(),
        MUTED,
    );
    trunc_at(
        &painter,
        egui::Rect::from_min_size(
            Pos2::new(left + geometry.days_right - geometry.days_w, top),
            Vec2::new(geometry.days_w, OV_TABLE_HEADER_H),
        ),
        Align2::RIGHT_CENTER,
        "剩余天数",
        small.clone(),
        MUTED,
    );
    painter.line_segment(
        [
            Pos2::new(left, top + OV_TABLE_HEADER_H),
            Pos2::new(left + geometry.header_line_w, top + OV_TABLE_HEADER_H),
        ],
        Stroke::new(1.0, BORDER),
    );
}

fn table_view(
    app: &App,
    ui: &mut Ui,
    visible: &[usize],
    now: chrono::DateTime<Utc>,
    best: Option<usize>,
    width: f32,
    action: &mut Option<Action>,
) {
    let geometry = table_geometry(width);
    let left = ui.max_rect().left();
    let top = ui.max_rect().top();
    let content_height = visible.len() as f32 * OV_ROW_H;
    ui.allocate_space(Vec2::new(ui.available_width(), content_height));
    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    let small = FontId::proportional(CARD_TITLE_PT);

    let name_font = FontId::proportional(13.5 * 4.0 / 3.0);
    let labels = ["5 小时", "每周", "月度"];
    let clip = ui.clip_rect();

    for (offset, index) in visible.iter().enumerate() {
        let account = &app.accounts[*index];
        let row_top = top + offset as f32 * OV_ROW_H;
        let row = egui::Rect::from_min_size(
            Pos2::new(left + 1.0, row_top),
            Vec2::new(geometry.row_width, OV_ROW_H),
        );
        if row.bottom() < clip.top() || row.top() > clip.bottom() {
            continue;
        }

        let response = ui.interact(row, Id::unique(("ov_row", account.id)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &account.name));

        let limited = is_limited(account);
        if limited {
            painter.rect_filled(row, 0.0, OVERVIEW_LIMITED_BG);
        }
        if response.hovered() {
            painter.rect_filled(row, 0.0, ROW_HOVER);
        }
        painter.line_segment(
            [
                Pos2::new(row.left(), row.bottom()),
                Pos2::new(row.right(), row.bottom()),
            ],
            Stroke::new(1.0, BORDER),
        );

        let avatar = egui::Rect::from_min_size(
            Pos2::new(row.left() + geometry.avatar_x, row.top() + 10.0),
            Vec2::splat(OV_AVATAR_SIZE),
        );
        painter.rect_filled(
            avatar,
            9.0,
            if limited { PILL_DANGER_BG } else { PILL_ACCENT_BG },
        );
        let initial = account
            .name
            .chars()
            .next()
            .map(|c| c.to_uppercase().next().unwrap_or(c))
            .unwrap_or('?');
        painter.text(
            avatar.center(),
            Align2::CENTER_CENTER,
            initial,
            FontId::proportional(13.0 * 4.0 / 3.0),
            if limited { DANGER } else { ACCENT },
        );

        trunc_at(
            &painter,
            egui::Rect::from_min_size(
                Pos2::new(row.left() + geometry.name_x, row.top() + 8.0),
                Vec2::new(geometry.name_w, 18.0),
            ),
            Align2::LEFT_CENTER,
            &account.name,
            name_font.clone(),
            TEXT,
        );

        if best == Some(*index) {
            let badge = egui::Rect::from_min_size(
                Pos2::new(row.left() + geometry.badge_x, row.top() + 9.0),
                Vec2::new(40.0, 14.0),
            );
            painter.rect_filled(badge, 4.0, PILL_SUCCESS_BG);
            painter.text(
                badge.center(),
                Align2::CENTER_CENTER,
                "推荐",
                small.clone(),
                SUCCESS,
            );
        }

        let note = row_note(account);
        trunc_at(
            &painter,
            egui::Rect::from_min_size(
                Pos2::new(row.left() + geometry.name_x, row.top() + 29.0),
                Vec2::new((geometry.badge_x - geometry.name_x).max(0.0), 14.0),
            ),
            Align2::LEFT_CENTER,
            &note,
            FontId::proportional(CARD_TITLE_PT),
            MUTED,
        );

        let (kind, status) = account_status(account);
        let status_font = FontId::proportional(CARD_TITLE_PT);
        // 状态徽章永不越过剩余天数列（至少留 8pt 间隙）。
        let status_w = (measure(ui, status, status_font.clone()) + 20.0)
            .min(geometry.status_w);
        let status_pill = egui::Rect::from_min_size(
            Pos2::new(row.left() + geometry.status_x, row.top() + 12.0),
            Vec2::new(status_w, 20.0),
        );
        painter.rect_filled(status_pill, 10.0, pill_background(kind));
        trunc_at(
            &painter,
            status_pill,
            Align2::CENTER_CENTER,
            status,
            status_font,
            status_color(kind),
        );

        let (days_text, days_color) = match account.usage.as_ref() {
            Some(usage) => (
                format!("{} 天", usage::days_left(usage.monthly.resets_at, now)),
                TEXT,
            ),
            None => ("—".to_string(), MUTED),
        };
        trunc_at(
            &painter,
            egui::Rect::from_min_size(
                Pos2::new(
                    row.left() + geometry.days_right - geometry.days_w,
                    row.top() + 6.0,
                ),
                Vec2::new(geometry.days_w, 20.0),
            ),
            Align2::RIGHT_CENTER,
            &days_text,
            name_font.clone(),
            days_color,
        );
        trunc_at(
            &painter,
            egui::Rect::from_min_size(
                Pos2::new(
                    row.left() + geometry.days_right - geometry.days_w,
                    row.top() + 28.0,
                ),
                Vec2::new(geometry.days_w, 14.0),
            ),
            Align2::RIGHT_CENTER,
            "周期剩余",
            FontId::proportional(SMALL_PT),
            MUTED,
        );

        let meters: [Option<&Meter>; 3] = match account.usage.as_ref() {
            Some(usage) => [
                Some(&usage.rolling),
                Some(&usage.weekly),
                Some(&usage.monthly),
            ],
            None => [None, None, None],
        };
        for i in 0..3 {
            let cell_x = row.left() + geometry.quota_x[i];
            let (value, color) = match meters[i] {
                Some(meter) => (usage::remaining_text(meter), severity_color(meter)),
                None => ("—".to_string(), MUTED),
            };
            label_value_row(
                ui,
                &painter,
                cell_x,
                cell_x + geometry.quota_w,
                row.top() + OV_QUOTA_LABEL_Y,
                OV_QUOTA_LABEL_H,
                labels[i],
                &value,
                color,
                OV_QUOTA_GAP,
            );
            quota_bar(
                &painter,
                egui::Rect::from_min_size(
                    Pos2::new(cell_x, row.top() + OV_QUOTA_BAR_Y),
                    Vec2::new(geometry.quota_w, OV_BAR_H),
                ),
                meters[i],
            );
        }

        if response.clicked() {
            *action = Some(Action::OpenAccount(account.id));
        }
    }
}

fn cards_view(
    app: &App,
    ui: &mut Ui,
    visible: &[usize],
    now: chrono::DateTime<Utc>,
    best: Option<usize>,
    width: f32,
    action: &mut Option<Action>,
) {
    let layout = card_grid_geometry(width);
    let card_w = layout.card_w;
    let left = ui.max_rect().left();
    let top = ui.max_rect().top();
    let rows = (visible.len() + 1) / 2;
    let content_height = rows as f32 * (layout.card_h + layout.gap) - layout.gap;
    ui.allocate_space(Vec2::new(ui.available_width(), content_height.max(0.0)));
    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    let clip = ui.clip_rect();
    let small = FontId::proportional(CARD_TITLE_PT);
    let labels = ["5 小时", "每周", "月度"];

    for (offset, index) in visible.iter().enumerate() {
        let account = &app.accounts[*index];
        let x = left + (offset % 2) as f32 * (card_w + layout.gap);
        let y = top + (offset / 2) as f32 * (layout.card_h + layout.gap);
        let bounds =
            egui::Rect::from_min_size(Pos2::new(x, y), Vec2::new(card_w, layout.card_h));
        if bounds.bottom() < clip.top() || bounds.top() > clip.bottom() {
            continue;
        }

        let response = ui.interact(bounds, Id::unique(("ov_card", account.id)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &account.name));

        let limited = is_limited(account);
        let border = if limited { DANGER } else { BORDER };
        let fill = if response.hovered() { ROW_HOVER } else { CARD };
        painter.rect(
            bounds,
            10.0,
            fill,
            Stroke::new(1.0, border),
            StrokeKind::Inside,
        );

        let (kind, status) = account_status(account);
        let status_font = FontId::proportional(CARD_TITLE_PT);
        // 状态徽章右对齐；名称与推荐徽章依次从右侧让位，三者互不重叠。
        let status_w = (measure(ui, status, status_font.clone()) + 20.0)
            .min((card_w - 84.0).max(20.0));
        let header_right = x + card_w - 12.0;
        let status_pill = egui::Rect::from_min_size(
            Pos2::new(header_right - status_w, y + 9.0),
            Vec2::new(status_w, 20.0),
        );
        let mut name_right = header_right - status_w - OV_QUOTA_GAP;
        if best == Some(*index) {
            let badge =
                egui::Rect::from_min_size(Pos2::new(name_right - 40.0, y + 11.0), Vec2::new(40.0, 14.0));
            painter.rect_filled(badge, 4.0, PILL_SUCCESS_BG);
            painter.text(
                badge.center(),
                Align2::CENTER_CENTER,
                "推荐",
                small.clone(),
                SUCCESS,
            );
            name_right = badge.left() - 6.0;
        }
        trunc_at(
            &painter,
            egui::Rect::from_min_size(
                Pos2::new(x + 12.0, y + 8.0),
                Vec2::new((name_right - (x + 12.0)).max(0.0), 18.0),
            ),
            Align2::LEFT_CENTER,
            &account.name,
            FontId::proportional(13.0 * 4.0 / 3.0),
            TEXT,
        );
        painter.rect_filled(status_pill, 10.0, pill_background(kind));
        trunc_at(
            &painter,
            status_pill,
            Align2::CENTER_CENTER,
            status,
            status_font,
            status_color(kind),
        );

        let meters: [Option<&Meter>; 3] = match account.usage.as_ref() {
            Some(usage) => [
                Some(&usage.rolling),
                Some(&usage.weekly),
                Some(&usage.monthly),
            ],
            None => [None, None, None],
        };
        for i in 0..3 {
            let row_y = y + 40.0 + i as f32 * 28.0;
            let (value, color) = match meters[i] {
                Some(meter) => (usage::remaining_text(meter), severity_color(meter)),
                None => ("—".to_string(), MUTED),
            };
            label_value_row(
                ui,
                &painter,
                x + 12.0,
                x + card_w - 12.0,
                row_y + 1.0,
                14.0,
                labels[i],
                &value,
                color,
                OV_QUOTA_GAP,
            );
            quota_bar(
                &painter,
                egui::Rect::from_min_size(
                    Pos2::new(x + 12.0, row_y + 16.0),
                    Vec2::new((card_w - 24.0).max(0.0), OV_BAR_H),
                ),
                meters[i],
            );
        }

        trunc_at(
            &painter,
            egui::Rect::from_min_size(Pos2::new(x + 12.0, y + 124.0), Vec2::new(106.0, 14.0)),
            Align2::LEFT_CENTER,
            "账期剩余",
            FontId::proportional(CARD_TITLE_PT),
            MUTED,
        );
        let (days_text, days_color) = match account.usage.as_ref() {
            Some(usage) => (
                format!("{} 天", usage::days_left(usage.monthly.resets_at, now)),
                TEXT,
            ),
            None => ("—".to_string(), MUTED),
        };
        trunc_at(
            &painter,
            egui::Rect::from_min_size(
                Pos2::new(x + card_w - 12.0 - 100.0, y + 121.0),
                Vec2::new(100.0, 20.0),
            ),
            Align2::RIGHT_CENTER,
            &days_text,
            FontId::proportional(13.5 * 4.0 / 3.0),
            days_color,
        );

        if response.clicked() {
            *action = Some(Action::OpenAccount(account.id));
        }
    }
}

fn status_bar(app: &App, ui: &mut Ui, action: &mut Option<Action>) {
    let at = origin(ui);
    let window = ui.max_rect().size();
    let content = content_geometry(window);
    let left = content.left;
    let right = content.right();
    let top = window.y - STATUS_BAR_FROM_BOTTOM;
    let sync_rect = egui::Rect::from_min_size(
        at + Vec2::new(right - 8.0 - 72.0, top + 16.0),
        Vec2::new(72.0, 15.0),
    );
    ui.painter().line_segment(
        [at + Vec2::new(left, top), at + Vec2::new(right, top)],
        Stroke::new(1.0, BORDER),
    );
    ui.painter()
        .circle_filled(at + Vec2::new(left + 10.0, top + 8.0), 3.5, SUCCESS);

    let error = match app.view {
        View::Dashboard => app
            .selected_account()
            .and_then(|account| account.error.as_deref()),
        _ => app
            .accounts
            .iter()
            .find_map(|account| account.error.as_deref()),
    }
    .or(app.startup_warning.as_deref());

    let status_left = left + 20.0;
    let status_right = (sync_rect.left() - at.x - 12.0).max(status_left);
    let status_rect = egui::Rect::from_min_size(
        at + Vec2::new(status_left, top + 0.5),
        Vec2::new(status_right - status_left, 14.0),
    );
    match error {
        Some(error) => {
            let response = ui.interact(status_rect, Id::unique("status_error"), Sense::hover());
            response.on_hover_text(error);
            trunc_at(
                ui.painter(),
                status_rect,
                Align2::LEFT_CENTER,
                &format!("刷新失败：{error}"),
                FontId::proportional(BODY_PT),
                DANGER,
            );
        }
        None => plain(
            ui,
            status_rect.left_center(),
            Align2::LEFT_CENTER,
            "监控运行中",
            FontId::proportional(BODY_PT),
            MUTED,
        ),
    }

    let right_text = if app.fixture_mode {
        "调试模式".to_string()
    } else if app.fetching_cycle {
        "每 60 秒自动刷新 (刷新中)".to_string()
    } else {
        format!("每 60 秒自动刷新 ({}s)", app.seconds_until_refresh())
    };
    trunc(
        ui,
        egui::Rect::from_min_size(
            at + Vec2::new(right - 8.0 - 172.0, top + 0.5),
            Vec2::new(172.0, 14.0),
        ),
        Align2::RIGHT_CENTER,
        &right_text,
        FontId::proportional(BODY_PT),
        MUTED,
    );

    let newest = match app.view {
        View::Dashboard => app.selected_account().and_then(|account| account.last_updated),
        _ => app
            .accounts
            .iter()
            .filter_map(|account| account.last_updated)
            .max(),
    };
    let fetching = app.fetching_cycle || app.accounts.iter().any(|account| account.fetching);
    let small = FontId::proportional(BODY_PT);
    if let Some(updated) = newest {
        let mut x = left + 8.0;
        plain(
            ui,
            at + Vec2::new(x, top + 23.5),
            Align2::LEFT_CENTER,
            "上次更新 ",
            small.clone(),
            MUTED,
        );
        x += measure(ui, "上次更新 ", small.clone());
        let clock = format!("{}", updated.format("%H:%M:%S"));
        let mono = FontId::monospace(BODY_PT);
        plain(
            ui,
            at + Vec2::new(x, top + 23.5),
            Align2::LEFT_CENTER,
            &clock,
            mono.clone(),
            TEXT,
        );
        x += measure(ui, &clock, mono);

        let cache = match app.view {
            View::Dashboard => app
                .selected_account()
                .filter(|account| account.from_cache && account.usage.is_some()),
            _ => app
                .accounts
                .iter()
                .find(|account| account.from_cache && account.usage.is_some()),
        };
        if cache.is_some() {
            let note = if fetching {
                " · 缓存数据 · 正在刷新…"
            } else {
                " · 缓存数据 · 数据来自 opencode.ai"
            };
            trunc(
                ui,
                egui::Rect::from_min_size(
                    at + Vec2::new(x, top + 16.0),
                    Vec2::new(
                        (sync_rect.left() - at.x - 8.0 - x).max(0.0),
                        15.0,
                    ),
                ),
                Align2::LEFT_CENTER,
                note,
                small,
                MUTED,
            );
        }
    } else {
        plain(
            ui,
            at + Vec2::new(left + 8.0, top + 23.5),
            Align2::LEFT_CENTER,
            "正在获取用量…",
            small,
            MUTED,
        );
    }

    let sync = ui.interact(sync_rect, Id::unique("status_sync"), Sense::click());
    sync.widget_info(|| WidgetInfo::labeled(Role::Button, true, "立即同步"));
    trunc(
        ui,
        sync_rect,
        Align2::RIGHT_CENTER,
        "立即同步",
        FontId::proportional(BODY_PT),
        if sync.hovered() { TEXT } else { ACCENT },
    );
    if sync.clicked() {
        *action = Some(Action::Refresh);
    }
}

fn plan_card(
    ui: &Ui,
    account: &crate::app::Account,
    now: chrono::DateTime<Utc>,
    bounds: egui::Rect,
) {
    card(ui, bounds);
    let split = plan_split(bounds.width());
    let meta_x = bounds.left() + split;

    plain(
        ui,
        Pos2::new(bounds.left() + 16.0, bounds.top() + 22.0),
        Align2::LEFT_CENTER,
        "套餐剩余",
        FontId::proportional(SMALL_PT),
        MUTED,
    );

    match account.usage.as_ref() {
        Some(usage) => {
            let days = usage::days_left(usage.monthly.resets_at, now).to_string();
            let number_font = FontId::proportional(NUMBER_PT);
            let number_rect = egui::Rect::from_min_size(
                Pos2::new(bounds.left() + 16.0, bounds.top() + 24.5),
                Vec2::new((split - 16.0).max(20.0), 43.0),
            );
            trunc(ui, number_rect, Align2::LEFT_CENTER, &days, number_font.clone(), TEXT);
            let number_width = measure(ui, &days, number_font).min(number_rect.width());
            let suffix_left = bounds.left() + 20.0 + number_width;
            let suffix_right = meta_x - 8.0;
            trunc(
                ui,
                egui::Rect::from_min_size(
                    Pos2::new(suffix_left, bounds.top() + 24.5),
                    Vec2::new((suffix_right - suffix_left).max(0.0), 43.0),
                ),
                Align2::LEFT_CENTER,
                " 天",
                FontId::proportional(CARD_TITLE_PT),
                MUTED,
            );

            let meta = egui::Rect::from_min_size(
                Pos2::new(meta_x, bounds.top()),
                Vec2::new((bounds.right() - 16.0 - meta_x).max(0.0), 100.0),
            );
            plain(
                ui,
                Pos2::new(meta.left(), bounds.top() + 24.0),
                Align2::LEFT_CENTER,
                "本期结束",
                FontId::proportional(SMALL_PT),
                MUTED,
            );
            trunc(
                ui,
                egui::Rect::from_min_size(
                    Pos2::new(meta.left(), bounds.top() + 34.0),
                    Vec2::new(meta.width(), 20.0),
                ),
                Align2::LEFT_CENTER,
                &usage::format_local(usage.monthly.resets_at),
                FontId::proportional(BODY_PT),
                TEXT,
            );
        }
        None => {
            plain(
                ui,
                Pos2::new(bounds.left() + 16.0, bounds.top() + 46.0),
                Align2::LEFT_CENTER,
                "—",
                FontId::proportional(NUMBER_PT),
                MUTED,
            );
            plain(
                ui,
                Pos2::new(meta_x, bounds.top() + 24.0),
                Align2::LEFT_CENTER,
                "本期结束",
                FontId::proportional(SMALL_PT),
                MUTED,
            );
            plain(
                ui,
                Pos2::new(meta_x, bounds.top() + 44.0),
                Align2::LEFT_CENTER,
                "等待数据",
                FontId::proportional(BODY_PT),
                MUTED,
            );
        }
    }
}

fn quota_card(
    ui: &Ui,
    account: &crate::app::Account,
    now: chrono::DateTime<Utc>,
    bounds: egui::Rect,
) {
    card(ui, bounds);
    plain(
        ui,
        Pos2::new(bounds.left() + 16.0, bounds.top() + 23.0),
        Align2::LEFT_CENTER,
        "额度用量",
        FontId::proportional(CARD_TITLE_PT),
        TEXT,
    );

    let left = bounds.left() + 16.0;
    let bar_width = (bounds.right() - 16.0 - left).max(1.0);
    if let Some(usage) = account.usage.as_ref() {
        quota_row(
            ui,
            left,
            bar_width,
            bounds.top() + 42.0,
            "5 小时额度",
            &usage.rolling,
            usage::rolling_subtitle(&usage.rolling, now),
        );
        quota_row(
            ui,
            left,
            bar_width,
            bounds.top() + 102.0,
            "每周额度",
            &usage.weekly,
            usage::weekly_subtitle(&usage.weekly, now),
        );
        quota_row(
            ui,
            left,
            bar_width,
            bounds.top() + 162.0,
            "月度额度",
            &usage.monthly,
            usage::monthly_subtitle(&usage.monthly),
        );
    } else {
        let subtitle = if account.fetching { "获取中" } else { "等待数据" };
        for (offset, label) in [
            (42.0, "5 小时额度"),
            (102.0, "每周额度"),
            (162.0, "月度额度"),
        ] {
            quota_placeholder(ui, left, bar_width, bounds.top() + offset, label, subtitle);
        }
    }
}

fn quota_row(
    ui: &Ui,
    left: f32,
    width: f32,
    top: f32,
    label: &str,
    meter: &Meter,
    subtitle: String,
) {
    plain(
        ui,
        Pos2::new(left, top + 9.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(BODY_PT),
        TEXT,
    );
    let remaining = usage::remaining_text(meter);
    let color = severity_color(meter);
    plain(
        ui,
        Pos2::new(left + width, top + 9.0),
        Align2::RIGHT_CENTER,
        &remaining,
        FontId::proportional(CARD_TITLE_PT),
        color,
    );

    let bar = egui::Rect::from_min_size(Pos2::new(left, top + 22.0), Vec2::new(width, 6.0));
    ui.painter().rect_filled(bar, 3.0, BORDER);
    let used = if meter.status == usage::MeterStatus::RateLimited {
        100.0
    } else {
        meter.percent
    };
    let filled = (width * used as f32 / 100.0).clamp(0.0, width);
    if filled > 0.0 {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(bar.min, Vec2::new(filled, bar.height())),
            3.0,
            color,
        );
    }

    trunc(
        ui,
        egui::Rect::from_min_size(Pos2::new(left, top + 34.0), Vec2::new(width, 16.0)),
        Align2::LEFT_CENTER,
        &subtitle,
        FontId::proportional(SMALL_PT),
        MUTED,
    );
}

fn quota_placeholder(ui: &Ui, left: f32, width: f32, top: f32, label: &str, subtitle: &str) {
    plain(
        ui,
        Pos2::new(left, top + 9.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(BODY_PT),
        TEXT,
    );
    plain(
        ui,
        Pos2::new(left + width, top + 9.0),
        Align2::RIGHT_CENTER,
        "—",
        FontId::proportional(BODY_PT),
        MUTED,
    );
    let bar = egui::Rect::from_min_size(Pos2::new(left, top + 22.0), Vec2::new(width, 6.0));
    ui.painter().rect_filled(bar, 3.0, BORDER);
    trunc(
        ui,
        egui::Rect::from_min_size(Pos2::new(left, top + 34.0), Vec2::new(width, 16.0)),
        Align2::LEFT_CENTER,
        subtitle,
        FontId::proportional(SMALL_PT),
        MUTED,
    );
}

fn severity_color(meter: &Meter) -> Color32 {
    match usage::severity(meter) {
        Severity::Ok => SUCCESS,
        Severity::Warning => WARNING,
        Severity::Danger => DANGER,
    }
}

fn key_card(
    app: &App,
    ui: &mut Ui,
    account: &crate::app::Account,
    bounds: egui::Rect,
    action: &mut Option<Action>,
) {
    card(ui, bounds);

    plain(
        ui,
        Pos2::new(bounds.left() + 16.0, bounds.top() + 19.0),
        Align2::LEFT_CENTER,
        "API Key",
        FontId::proportional(SMALL_PT),
        MUTED,
    );

    let copy = egui::Rect::from_min_size(
        Pos2::new(bounds.right() - 72.0, bounds.top() + 18.0),
        Vec2::new(56.0, 30.0),
    );
    let show = egui::Rect::from_min_size(
        Pos2::new(copy.left() - 8.0 - 56.0, bounds.top() + 18.0),
        Vec2::new(56.0, 30.0),
    );
    let key_text = match account.key.as_deref() {
        Some(key) if app.show_key => key.to_owned(),
        Some(key) => mask_key(key),
        None => "—".to_owned(),
    };
    let text_left = bounds.left() + 16.0;
    trunc(
        ui,
        egui::Rect::from_min_size(
            Pos2::new(text_left, bounds.top() + 30.0),
            Vec2::new((show.left() - 8.0 - text_left).max(0.0), 20.0),
        ),
        Align2::LEFT_CENTER,
        &key_text,
        FontId::monospace(KEY_PT),
        if account.key.is_some() { TEXT } else { MUTED },
    );

    let has_key = account.key.is_some();
    if button(
        ui,
        show,
        Id::unique("reveal_key"),
        if app.show_key { "隐藏" } else { "显示" },
        ButtonKind::Secondary,
        has_key,
    ) {
        *action = Some(Action::ToggleReveal);
    }
    if button(
        ui,
        copy,
        Id::unique("copy_key"),
        if app.copied_until.is_some() {
            "已复制"
        } else {
            "复制"
        },
        ButtonKind::Secondary,
        has_key,
    ) {
        *action = Some(Action::Copy);
    }

    plain(
        ui,
        Pos2::new(bounds.left() + 16.0, bounds.top() + 59.0),
        Align2::LEFT_CENTER,
        "使用 Windows DPAPI 加密保存在本机",
        FontId::proportional(SMALL_PT),
        MUTED,
    );
}

// ---- Form --------------------------------------------------------------

fn form(app: &mut App, ui: &mut Ui, action: &mut Option<Action>) {
    let geometry = form_geometry(ui.max_rect().size());
    let content_left = geometry.content.left;
    let content_width = content_width(ui);
    let title = match app.form_mode {
        FormMode::Add => "添加账户",
        FormMode::Edit(_) => "编辑账户",
    };
    trunc(
        ui,
        rect(ui, content_left, 20.0, content_width, 32.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(CONTENT_TITLE_PT),
        TEXT,
    );
    trunc(
        ui,
        rect(ui, content_left, 56.0, content_width, 16.0),
        Align2::LEFT_CENTER,
        "输入 OpenCode Go 的账户名称和 API Key",
        FontId::proportional(SMALL_PT),
        MUTED,
    );

    for (y, label) in [(100.0, "账户名称"), (176.0, "API Key")] {
        plain(
            ui,
            Pos2::new(content_left, y + 8.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(BODY_PT),
            MUTED,
        );
    }

    if app.focus_name {
        ui.ctx().memory_mut(|memory| memory.request_focus(name_id()));
        app.focus_name = false;
    }

    let name_response = text_field(
        ui,
        rect(ui, content_left, 120.0, content_width, 38.0),
        rect(ui, content_left + 10.0, 127.0, content_width - 20.0, 24.0),
        name_id(),
        &mut app.form_name,
        false,
    );

    let show_key_frame = rect(
        ui,
        geometry.show.0,
        geometry.show.1,
        geometry.show.2,
        geometry.show.3,
    );
    let key_width = geometry.key_w;
    let key_response = text_field(
        ui,
        rect(ui, content_left, 196.0, key_width, 38.0),
        rect(ui, content_left + 10.0, 203.0, key_width - 20.0, 24.0),
        key_id(),
        &mut app.form_key,
        !app.show_key_form,
    );
    if button(
        ui,
        show_key_frame,
        Id::unique("show_key_form"),
        if app.show_key_form { "隐藏" } else { "显示" },
        ButtonKind::Secondary,
        true,
    ) {
        *action = Some(Action::ToggleShowKeyForm);
    }

    for (y, text) in [
        (
            252.0,
            "获取方式：opencode.ai/console → API Keys → 创建个人 API Key",
        ),
        (
            270.0,
            "Go / Go Plus 可用个人 Key 或服务账号 Key；Go Teams 用成员个人 Key。",
        ),
        (292.0, "Key 仅用于请求用量接口，"),
        (310.0, "并使用 Windows DPAPI 加密保存在本机。"),
    ] {
        trunc(
            ui,
            rect(ui, content_left, y, content_width, 16.0),
            Align2::LEFT_CENTER,
            text,
            FontId::proportional(SMALL_PT),
            MUTED,
        );
    }

    if let Some(error) = app.form_error.as_ref() {
        wrapped(
            ui,
            rect(ui, content_left, 328.0, content_width, 40.0),
            error,
            FontId::proportional(SMALL_PT),
            DANGER,
            2,
        );
    }

    if button(
        ui,
        rect(ui, content_left, 392.0, geometry.save_w, 40.0),
        Id::unique("save_account"),
        "保存并连接",
        ButtonKind::Primary,
        true,
    ) {
        *action = Some(Action::Save);
    }
    let show_cancel = !(app.accounts.is_empty() && matches!(app.form_mode, FormMode::Add));
    if show_cancel
        && button(
            ui,
            rect(
                ui,
                geometry.cancel.0,
                geometry.cancel.1,
                geometry.cancel.2,
                geometry.cancel.3,
            ),
            Id::unique("cancel_account"),
            "取消",
            ButtonKind::Secondary,
            true,
        )
    {
        *action = Some(Action::Cancel);
    }
    if matches!(app.form_mode, FormMode::Edit(_))
        && button(
            ui,
            rect(ui, content_left, 448.0, 100.0, 28.0),
            Id::unique("delete_account"),
            "删除账户",
            ButtonKind::DangerText,
            true,
        )
    {
        *action = Some(Action::AskDelete);
    }

    let submit = (name_response.lost_focus() || key_response.lost_focus())
        && ui.input(|i| i.key_pressed(Key::Enter));
    if submit {
        *action = Some(Action::Save);
    }
    if !app.confirm_delete
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        *action = Some(Action::Cancel);
    }
}

fn delete_modal(app: &mut App, ui: &mut Ui, action: &mut Option<Action>) {
    let name = app.edit_account_name().unwrap_or_default().to_string();
    let mut choice: Option<bool> = None;
    let modal = egui::Modal::new(Id::unique("confirm_delete"))
        .frame(
            Frame::new()
                .fill(CARD)
                .stroke(Stroke::new(1.0, BORDER))
                .corner_radius(10.0)
                .inner_margin(Margin::same(20)),
        )
        .show(ui.ctx(), |ui| {
            ui.set_width(400.0);
            ui.label(
                RichText::new(format!("确定删除账户“{name}”吗？此操作不可撤销。"))
                    .font(FontId::proportional(BODY_PT))
                    .color(TEXT),
            );
            ui.add_space(18.0);
            ui.horizontal(|ui| {
                let (yes, _) = ui.allocate_exact_size(Vec2::new(120.0, 36.0), Sense::hover());
                if button(
                    ui,
                    yes,
                    Id::unique("confirm_delete_yes"),
                    "是",
                    ButtonKind::Primary,
                    true,
                ) {
                    choice = Some(true);
                }
                ui.add_space(12.0);
                let (no, _) = ui.allocate_exact_size(Vec2::new(120.0, 36.0), Sense::hover());
                if button(
                    ui,
                    no,
                    Id::unique("confirm_delete_no"),
                    "否",
                    ButtonKind::Secondary,
                    true,
                ) {
                    choice = Some(false);
                }
            });
        });

    if choice == Some(true) {
        *action = Some(Action::ConfirmDelete);
    } else if choice == Some(false) || modal.should_close() {
        *action = Some(Action::CloseDelete);
    }
}

fn mask_key(key: &str) -> String {
    let count = key.chars().count();
    if count > 12 {
        let head: String = key.chars().take(4).collect();
        let tail: String = key
            .chars()
            .rev()
            .take(4)
            .collect::<Vec<char>>()
            .into_iter()
            .rev()
            .collect();
        format!("{head}••••••••{tail}")
    } else {
        "••••••••".to_string()
    }
}

// ---- 悬浮总览 ----------------------------------------------------------

/// 悬浮总览这一帧的窗口状态：关闭请求与位置/尺寸（逻辑点）。
#[derive(Default)]
pub struct PopupFrame {
    pub closed: bool,
    pub outer: Option<(i32, i32)>,
    pub size: Option<(i32, i32)>,
}

/// 宿主一个独立原生视口。位置只在保存值仍与显示器相交时恢复；
/// 尺寸来自配置并夹在最小尺寸内。
pub fn popup(app: &mut App, ctx: &egui::Context) -> PopupFrame {
    let (width, height) = app.popup_inner_size();
    let mut builder = egui::ViewportBuilder::default()
        .with_title(crate::app::POPUP_TITLE)
        .with_inner_size([width, height])
        .with_min_inner_size([
            crate::app::POPUP_MIN_WIDTH as f32,
            crate::app::POPUP_MIN_HEIGHT as f32,
        ])
        .with_resizable(true)
        .with_decorations(true)
        .with_always_on_top();
    if let (Some(x), Some(y)) = (app.config.popup_x, app.config.popup_y) {
        if let Some(position) = crate::visible_position(x, y, width, height) {
            builder = builder.with_position(position);
        }
    }

    let mut frame = PopupFrame::default();
    ctx.show_viewport_immediate(
        egui::ViewportId::from_hash_of("overview_popup"),
        builder,
        |ui, _class| {
            let (closed, outer, inner) = ui.ctx().input(|input| {
                let viewport = input.viewport();
                (
                    viewport.close_requested(),
                    viewport.outer_rect,
                    viewport.inner_rect,
                )
            });
            frame.closed = closed;
            if let Some(rect) = outer {
                frame.outer = Some((rect.min.x.round() as i32, rect.min.y.round() as i32));
            }
            if let Some(rect) = inner {
                let size = (rect.width().round() as i32, rect.height().round() as i32);
                if size.0 > 0 && size.1 > 0 {
                    frame.size = Some(size);
                }
            }
            popup_body(app, ui);
        },
    );
    frame
}

fn popup_body(app: &mut App, ui: &mut Ui) {
    let window = ui.max_rect();
    ui.painter().rect_filled(window, 0.0, BG);

    let pad = 16.0;
    let left = window.left() + pad;
    let right = window.right() - pad;
    let width = (right - left).max(0.0);
    let top = window.top() + pad;
    let (healthy, limited) = healthy_count(app);

    trunc(
        ui,
        egui::Rect::from_min_size(
            Pos2::new(left, top),
            Vec2::new((width - 72.0).max(0.0), 24.0),
        ),
        Align2::LEFT_CENTER,
        crate::app::POPUP_TITLE,
        FontId::proportional(OV_TITLE_PT),
        TEXT,
    );
    trunc(
        ui,
        egui::Rect::from_min_size(Pos2::new(left, top + 26.0), Vec2::new(width, 14.0)),
        Align2::LEFT_CENTER,
        &format!("{healthy} 个可用 · {limited} 个限流"),
        FontId::proportional(CARD_TITLE_PT),
        MUTED,
    );

    let any_key = app.accounts.iter().any(|account| account.key.is_some());
    let mut refresh = false;
    if button(
        ui,
        egui::Rect::from_min_size(
            Pos2::new(right - 64.0, top + 2.0),
            Vec2::new(64.0, 28.0),
        ),
        Id::unique("popup_refresh"),
        "刷新",
        ButtonKind::Secondary,
        !app.fetching_cycle && any_key,
    ) {
        refresh = true;
    }

    let divider_y = top + 50.0;
    ui.painter().line_segment(
        [
            Pos2::new(left, divider_y),
            Pos2::new(right, divider_y),
        ],
        Stroke::new(1.0, BORDER),
    );

    let scroll_bounds = egui::Rect::from_min_max(
        Pos2::new(left, divider_y + 8.0),
        Pos2::new(right, window.bottom() - 12.0),
    );
    let mut clicked = None;
    if app.accounts.is_empty() {
        let center = scroll_bounds.center();
        plain(
            ui,
            center - Vec2::new(0.0, 10.0),
            Align2::CENTER_CENTER,
            "还没有账户",
            FontId::proportional(BODY_PT),
            MUTED,
        );
        plain(
            ui,
            center + Vec2::new(0.0, 12.0),
            Align2::CENTER_CENTER,
            "点击主窗口「+ 添加账户」创建",
            FontId::proportional(SMALL_PT),
            MUTED,
        );
    } else {
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(scroll_bounds)
                .layout(egui::Layout::top_down(Align::Min)),
            |ui| {
                apply_thin_scroll_style(ui);
                egui::ScrollArea::vertical()
                    .id_salt("popup_accounts")
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for account in &app.accounts {
                            let card_w = ui.available_width();
                            let (bounds, response) = ui.allocate_exact_size(
                                Vec2::new(card_w, 126.0),
                                Sense::click(),
                            );
                            response.widget_info(|| {
                                WidgetInfo::labeled(Role::Button, true, &account.name)
                            });
                            popup_card(ui, bounds, account, response.hovered());
                            if response.clicked() {
                                clicked = Some(account.id);
                            }
                            ui.add_space(10.0);
                        }
                    });
            },
        );
    }

    if refresh {
        app.start_cycle(true);
    }
    if let Some(id) = clicked {
        app.overview_back = true;
        app.select_account(id);
        app.view = View::Dashboard;
        app.confirm_delete = false;
        app.show_key = false;
        ui.ctx().send_viewport_cmd_to(
            egui::ViewportId::ROOT,
            egui::ViewportCommand::Focus,
        );
    }
}

fn popup_card(ui: &Ui, bounds: egui::Rect, account: &Account, hovered: bool) {
    let painter = ui.painter();
    let limited = is_limited(account);
    let border = if limited {
        DANGER
    } else if hovered {
        MUTED
    } else {
        BORDER
    };
    painter.rect(
        bounds,
        8.0,
        if hovered { ROW_HOVER } else { CARD },
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    let pad = 12.0;
    let left = bounds.left() + pad;
    let right = bounds.right() - pad;
    let (kind, status) = account_status(account);
    let status_font = FontId::proportional(CARD_TITLE_PT);
    let status_w = (measure(ui, status, status_font.clone()) + 18.0)
        .min((bounds.width() * 0.45).max(30.0));
    let pill = egui::Rect::from_min_size(
        Pos2::new(right - status_w, bounds.top() + 8.0),
        Vec2::new(status_w, 18.0),
    );
    painter.rect_filled(pill, 9.0, pill_background(kind));
    trunc_at(
        painter,
        pill,
        Align2::CENTER_CENTER,
        status,
        status_font,
        status_color(kind),
    );

    trunc(
        ui,
        egui::Rect::from_min_size(
            Pos2::new(left, bounds.top() + 6.0),
            Vec2::new((pill.left() - 8.0 - left).max(0.0), 20.0),
        ),
        Align2::LEFT_CENTER,
        &account.name,
        FontId::proportional(13.5 * 4.0 / 3.0),
        TEXT,
    );

    let meters: [Option<&Meter>; 3] = match account.usage.as_ref() {
        Some(usage) => [
            Some(&usage.rolling),
            Some(&usage.weekly),
            Some(&usage.monthly),
        ],
        None => [None, None, None],
    };
    let labels = ["5 小时", "每周", "月度"];
    for i in 0..3 {
        let row_y = bounds.top() + 34.0 + i as f32 * 26.0;
        let (value, color) = match meters[i] {
            Some(meter) => (usage::remaining_text(meter), severity_color(meter)),
            None => ("—".to_string(), MUTED),
        };
        label_value_row(
            ui,
            painter,
            left,
            right,
            row_y,
            12.0,
            labels[i],
            &value,
            color,
            OV_QUOTA_GAP,
        );
        quota_bar(
            painter,
            egui::Rect::from_min_size(
                Pos2::new(left, row_y + 14.0),
                Vec2::new((right - left).max(0.0), 4.0),
            ),
            meters[i],
        );
    }

    trunc(
        ui,
        egui::Rect::from_min_size(Pos2::new(left, bounds.top() + 106.0), Vec2::new(80.0, 14.0)),
        Align2::LEFT_CENTER,
        "账期剩余",
        FontId::proportional(CARD_TITLE_PT),
        MUTED,
    );
    let (days_text, days_color) = match account.usage.as_ref() {
        Some(usage) => (
            format!("{} 天", usage::days_left(usage.monthly.resets_at, Utc::now())),
            TEXT,
        ),
        None => ("—".to_string(), MUTED),
    };
    trunc(
        ui,
        egui::Rect::from_min_size(
            Pos2::new(right - 100.0, bounds.top() + 104.0),
            Vec2::new(100.0, 16.0),
        ),
        Align2::RIGHT_CENTER,
        &days_text,
        FontId::proportional(13.5 * 4.0 / 3.0),
        days_color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_key_hides_middle() {
        assert_eq!(mask_key("sk-1234"), "••••••••");
        assert_eq!(mask_key("sk-abcdefghijkl"), "sk-a••••••••ijkl");
        assert_eq!(mask_key("sk-1234567890ab"), "sk-1••••••••90ab");
    }

    #[test]
    fn palette_matches_spec() {
        assert_eq!(BG, Color32::from_rgb(0x0D, 0x11, 0x17));
        assert_eq!(SIDEBAR, Color32::from_rgb(0x10, 0x15, 0x1C));
        assert_eq!(CARD, Color32::from_rgb(0x16, 0x1B, 0x22));
        assert_eq!(BORDER, Color32::from_rgb(0x21, 0x26, 0x2D));
        assert_eq!(TEXT, Color32::from_rgb(0xE6, 0xED, 0xF3));
        assert_eq!(MUTED, Color32::from_rgb(0x8B, 0x94, 0x9E));
        assert_eq!(ACCENT, Color32::from_rgb(0x2F, 0x81, 0xF7));
        assert_eq!(SUCCESS, Color32::from_rgb(0x3F, 0xB9, 0x50));
        assert_eq!(WARNING, Color32::from_rgb(0xD2, 0x99, 0x22));
        assert_eq!(DANGER, Color32::from_rgb(0xF8, 0x51, 0x49));
    }

    const TEST_SIZES: [Vec2; 3] = [
        Vec2::new(760.0, 600.0),
        Vec2::new(1200.0, 800.0),
        Vec2::new(1920.0, 1080.0),
    ];

    #[test]
    fn content_column_stays_inside_window() {
        for size in TEST_SIZES {
            let content = content_geometry(size);
            assert_eq!(content.left, CONTENT_LEFT);
            assert!(content.width >= 492.0, "content too narrow: {size:?}");
            assert_eq!(content.right(), size.x - PAGE_MARGIN);
            assert_eq!(content.top + content.height, size.y - PAGE_MARGIN);
            assert!(content.top >= 0.0);
        }
    }

    #[test]
    fn dashboard_cards_and_buttons_fit() {
        for size in TEST_SIZES {
            let geometry = dashboard_geometry(size);
            let content = content_geometry(size);
            let split = plan_split(content.width);
            assert!(split >= 200.0 && split <= 320.0, "bad split {split}");
            assert!(split < content.width, "meta column would vanish: {size:?}");
            assert!(geometry.plan_y + geometry.plan_h < geometry.quota_y);
            assert!(geometry.quota_y + geometry.quota_h < geometry.key_y);
            assert!(geometry.key_y + geometry.key_h <= geometry.status_top);
            assert_eq!(geometry.status_top, size.y - STATUS_BAR_FROM_BOTTOM);
            assert!(geometry.status_top > content.top);
        }
    }

    #[test]
    fn sidebar_anchors_add_and_toggle_at_bottom() {
        for size in TEST_SIZES {
            let geometry = sidebar_geometry(size);
            assert_eq!(geometry.panel.2, SIDEBAR_W);
            assert_eq!(geometry.panel.3, size.y - PAGE_MARGIN * 2.0);
            assert!(geometry.list.3 > 40.0, "account list collapsed: {size:?}");
            assert!(geometry.add.1 > geometry.list.1);
            assert!(geometry.add.1 + geometry.add.3 <= geometry.toggle.1);
            assert_eq!(
                geometry.toggle.1 + geometry.toggle.3,
                size.y - PAGE_MARGIN
            );
            assert!(geometry.toggle.1 + geometry.toggle.3 <= geometry.panel.1 + geometry.panel.3);
        }
    }

    #[test]
    fn overview_grid_stretches_horizontally() {
        for size in TEST_SIZES {
            let geometry = overview_geometry(size);
            let content = geometry.content;
            let cell_w = (content.width - OV_KPI_GAP_X) / 2.0;
            for (index, cell) in geometry.kpi.iter().enumerate() {
                assert!(cell.2 > 0.0 && cell.3 > 0.0, "kpi {index} empty: {size:?}");
                assert!((cell.2 - cell_w).abs() < 0.01);
                assert!(cell.0 >= content.left);
                assert!(cell.0 + cell.2 <= content.right() + 0.01);
            }
            assert_eq!(geometry.kpi[1].0 + geometry.kpi[1].2, content.right());
            assert!(geometry.list.1 > geometry.row2_y);
            assert!(geometry.list.3 > 0.0, "list collapsed: {size:?}");
            assert_eq!(geometry.list.2, content.width);
            assert_eq!(geometry.list.1 + geometry.list.3, size.y - 60.0);
            assert_eq!(geometry.sort.0 + geometry.sort.2, content.right());
            assert_eq!(geometry.search.0, content.left);
            assert!(geometry.search.0 + geometry.search.2 <= geometry.sort.0);
            assert!(geometry.search.2 >= 120.0);
            assert_eq!(geometry.status_top, size.y - STATUS_BAR_FROM_BOTTOM);
            assert!(geometry.status_top > geometry.list.1 + geometry.list.3);
        }
    }

    #[test]
    fn table_columns_monotonic_and_inside_content() {
        for size in TEST_SIZES {
            let width = content_geometry(size).width;
            let geometry = table_geometry(width);
            assert!(geometry.row_width > 0.0);
            assert!(geometry.name_w > 0.0, "name column collapsed: {size:?}");
            assert!(geometry.avatar_x < geometry.name_x);
            assert!(geometry.name_x + geometry.name_w <= geometry.badge_x);
            assert!(geometry.badge_x + 40.0 <= geometry.status_x);
            assert!(geometry.status_x + geometry.status_w <= geometry.days_right - geometry.days_w);
            assert!(geometry.days_right + 16.0 <= width + 0.01);
            assert!(geometry.quota_w > 0.0, "quota column collapsed: {size:?}");
            assert!(geometry.quota_x[0] < geometry.quota_x[1]);
            assert!(geometry.quota_x[1] < geometry.quota_x[2]);
            let last_right = geometry.quota_x[2] + geometry.quota_w;
            assert!(last_right <= geometry.days_right - geometry.days_w);
            assert!(geometry.days_right - geometry.days_w - last_right >= 11.99);
            for (index, x) in geometry.quota_x.iter().enumerate() {
                assert!(*x + geometry.quota_w <= width, "quota {index} clipped");
            }
            assert_eq!(geometry.header_line_w, width - 2.0);
        }
    }

    #[test]
    fn card_grid_uses_two_proportional_columns() {
        for size in TEST_SIZES {
            let width = content_geometry(size).width;
            let geometry = card_grid_geometry(width);
            assert!(geometry.card_w > 0.0);
            assert_eq!(geometry.card_h, OV_CARD_H);
            assert!((geometry.card_w * 2.0 + geometry.gap - width).abs() < 0.01);
        }
    }

    #[test]
    fn form_fields_and_buttons_split_width() {
        for size in TEST_SIZES {
            let geometry = form_geometry(size);
            let content = geometry.content;
            assert!(geometry.key_w > 0.0);
            assert_eq!(geometry.show.0 + geometry.show.2, content.right());
            assert!(content.left + geometry.key_w + 8.0 == geometry.show.0);
            assert!(geometry.save_w > 0.0);
            assert!(geometry.cancel.2 > 0.0);
            assert_eq!(geometry.cancel.0 + geometry.cancel.2, content.right());
            assert!(content.left + geometry.save_w < geometry.cancel.0);
        }
    }

    #[test]
    fn overview_kpi_cells_stack_two_rows() {
        let geometry = overview_geometry(Vec2::new(762.0, 632.0));
        assert_eq!(geometry.kpi[0].1, geometry.kpi[1].1);
        assert_eq!(geometry.kpi[2].1, geometry.kpi[3].1);
        assert!(geometry.kpi[2].1 >= geometry.kpi[0].1 + OV_KPI_H + OV_KPI_GAP_Y);
        for cell in geometry.kpi {
            assert!(cell.2 > 0.0 && cell.3 > 0.0);
            assert!(cell.0 + cell.2 <= geometry.content.right() + 0.01);
        }
        assert!(geometry.kpi[2].1 + OV_KPI_H < geometry.toolbar_y);
    }

    #[test]
    fn kpi_text_bands_are_disjoint() {
        for size in TEST_SIZES {
            let width = (content_geometry(size).width - OV_KPI_GAP_X) / 2.0;
            let cell =
                egui::Rect::from_min_size(Pos2::new(248.0, 88.0), Vec2::new(width, OV_KPI_H));
            let [label, value, foot] = kpi_text_bands(cell);
            assert!(label.bottom() < value.top());
            assert!(value.bottom() < foot.top());
            assert!(foot.bottom() <= cell.bottom());
            assert!(label.left() >= cell.left() && foot.right() <= cell.right());
        }
    }

    #[test]
    fn overview_quota_strip_clears_days_column() {
        for size in TEST_SIZES {
            let geometry = table_geometry(content_geometry(size).width);
            let last_right = geometry.quota_x[2] + geometry.quota_w;
            assert!(last_right < geometry.days_right - geometry.days_w);
            assert!(geometry.quota_x[0] >= 0.0);
        }
    }
}
