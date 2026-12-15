//! 灵动岛的面板内容：展开面板（用量 / 账户 / 同步 / 设置）与收起胶囊。
//!
//! 全部用显式矩形绘制，不依赖 `ui.horizontal` / `ui.vertical` 的自动布局，
//! 因此在 240ms 形变期间坐标稳定、不会重排。

use chrono::{Datelike, Local};
use eframe::egui::{
    self, Align2, Color32, FontId, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui,
};

use crate::app::App;
use crate::config::IslandAnchor;
use crate::island::data::{self, CollapsedRing, QuotaState, ServiceSnapshot};
use crate::island::geometry::{self, LayoutMode};
use crate::island::widgets::{self, IslandIcon};
use crate::island::IslandTab;

const WEEKDAYS: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
const NAV: [(IslandTab, IslandIcon, &str); 3] = [
    (IslandTab::Usage, IslandIcon::Gauge, "用量"),
    (IslandTab::Accounts, IslandIcon::Accounts, "账户"),
    (IslandTab::Sync, IslandIcon::Sync, "同步"),
];
const TIER_LABELS: [&str; 3] = ["5 小时", "每周", "月度"];
const COLUMN_MIN_W: f32 = 250.0;
const COLUMN_HEIGHT: f32 = 268.0;

// ---- 入口 --------------------------------------------------------------

/// 展开面板：头部导航 + 当前页签内容。
pub fn draw(app: &mut App, ui: &mut Ui, panel: Rect, layout: LayoutMode, interactive: bool) {
    draw_header(app, ui, panel, layout, interactive);

    let body = Rect::from_min_max(
        egui::pos2(panel.left() + 16.0, panel.top() + header_h(layout) + 8.0),
        egui::pos2(panel.right() - 16.0, panel.bottom() - 14.0),
    );
    if body.width() <= 1.0 || body.height() <= 1.0 {
        return;
    }
    // 页签内容必须裁到 `body`：只依赖 ScrollArea 自身裁剪时，横向滚动区在
    // 垂直方向的边界是整个面板，行内容一旦越过 body.top() 就画到头部时钟/日期上。
    let outer_clip = ui.clip_rect();
    ui.set_clip_rect(body.intersect(outer_clip));
    match app.island.tab {
        IslandTab::Usage => usage_tab(app, ui, body, layout, interactive),
        IslandTab::Accounts => accounts_tab(app, ui, body, interactive),
        IslandTab::Sync => sync_tab(app, ui, body, interactive),
        IslandTab::Settings => settings_tab(app, ui, body, interactive),
    }
    ui.set_clip_rect(outer_clip);
}

/// 收起胶囊：状态圆点、月额度环形进度、时钟与展开箭头。
///
/// 圆点只要还有任一账户存有额度就是绿色，全部用尽才转红，拿不到任何数据时为灰色。
pub fn draw_collapsed(
    app: &mut App,
    ui: &mut Ui,
    panel: Rect,
    vertical: bool,
    rings: &[CollapsedRing],
) {
    let snaps = snapshots(app);
    let painter = ui.painter().clone();
    // 竖排胶囊只是加高，身份行仍占顶部一条 PILL_HEIGHT 高的横带。
    let top_row = if vertical {
        Rect::from_min_size(panel.min, egui::vec2(panel.width(), geometry::PILL_HEIGHT))
    } else {
        panel
    };
    let cy = top_row.center().y;
    let left = panel.left();
    let right = panel.right();

    let dot = match data::quota_state(&app.accounts) {
        QuotaState::Available => widgets::SUCCESS,
        QuotaState::Exhausted => widgets::DANGER,
        QuotaState::Unknown => widgets::FAINT,
    };
    painter.circle_filled(egui::pos2(left + 18.0, cy), 3.5, dot);

    let chevron = egui::pos2(right - 14.0, cy);
    widgets::paint_icon(
        &painter,
        chevron,
        11.0,
        IslandIcon::ChevronDown,
        widgets::MUTED,
    );

    let clock_font = FontId::proportional(10.0);
    let clock = Local::now().format("%H:%M").to_string();
    let clock_w = widgets::measure(ui, &clock, clock_font.clone());
    let clock_center = egui::pos2(chevron.x - 10.0 - clock_w * 0.5, cy);
    widgets::plain(
        ui,
        clock_center,
        Align2::CENTER_CENTER,
        &clock,
        clock_font,
        widgets::MUTED,
    );
    let clock_left = clock_center.x - clock_w * 0.5;

    // 横排时首个环紧跟状态圆点：环左缘正好落在圆点右侧 14px 处。
    let ring_start = left + 32.0 + 9.5;

    // 只有「没有可展示数据」的两种兜底状态才写字，其余情况整条横带留给环。
    let all_fetching = !snaps.is_empty()
        && snaps
            .iter()
            .all(|snap| snap.fetching && snap.meters.is_empty());
    let fallback = if app.accounts.is_empty() {
        Some("未配置账户")
    } else if all_fetching {
        Some("同步中…")
    } else {
        None
    };
    if let Some(label) = fallback {
        // 竖排时环带在下一行、只需让开时钟；横排时再让开首个环。
        let label_limit = if vertical || rings.is_empty() {
            clock_left - 8.0
        } else {
            (ring_start - 9.5 - 6.0).min(clock_left - 8.0)
        };
        let label_left = left + 32.0;
        widgets::trunc(
            ui,
            Rect::from_min_max(
                egui::pos2(label_left, top_row.top()),
                egui::pos2(label_limit.max(label_left), top_row.bottom()),
            ),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(11.5),
            widgets::TEXT,
        );
    }

    if vertical {
        for (index, ring) in rings.iter().enumerate() {
            let center = egui::pos2(
                panel.center().x,
                panel.top()
                    + geometry::PILL_HEIGHT
                    + 5.0
                    + geometry::RING_ROW * 0.5
                    + geometry::RING_ROW * index as f32,
            );
            paint_ring(ui, center, 11.0, ring);
        }
    } else {
        for (index, ring) in rings.iter().enumerate() {
            let center = egui::pos2(ring_start + geometry::RING_SLOT * index as f32, cy);
            paint_ring(ui, center, 9.5, ring);
        }
    }
}

/// 单个环形进度：状态色弧线 + 环内剩余百分比。
///
/// 剩余为 0 时 0 弧度什么也看不见，改用整圈红色描边表达「已用尽」。
fn paint_ring(ui: &Ui, center: egui::Pos2, radius: f32, ring: &CollapsedRing) {
    let label_color = if ring.remaining_percent == 0 {
        ui.painter()
            .circle_stroke(center, radius, Stroke::new(2.5, widgets::DANGER));
        widgets::DANGER
    } else {
        widgets::ring(
            ui.painter(),
            center,
            radius,
            ring.remaining_percent as f32 / 100.0,
            widgets::status_color(ring.health),
        );
        widgets::TEXT
    };
    widgets::plain(
        ui,
        center,
        Align2::CENTER_CENTER,
        &ring.remaining_percent.to_string(),
        FontId::proportional(8.0),
        label_color,
    );
}

// ---- 头部 --------------------------------------------------------------

const HEADER_H_HORIZONTAL: f32 = 56.0;
const HEADER_H_VERTICAL: f32 = 92.0;
/// 头部左右内边距。
const HEADER_PAD: f32 = 16.0;
const ACTION_BTN: f32 = 30.0;
const ACTION_GAP: f32 = 4.0;
/// 头部文字与导航/动作按钮之间至少保留的间隙。
const HEADER_TEXT_GAP: f32 = 8.0;

fn header_h(layout: LayoutMode) -> f32 {
    match layout {
        LayoutMode::Horizontal => HEADER_H_HORIZONTAL,
        LayoutMode::Vertical => HEADER_H_VERTICAL,
    }
}

fn draw_header(app: &mut App, ui: &mut Ui, panel: Rect, layout: LayoutMode, interactive: bool) {
    match layout {
        LayoutMode::Horizontal => horizontal_header(app, ui, panel, interactive),
        LayoutMode::Vertical => vertical_header(app, ui, panel, interactive),
    }
    let h = header_h(layout);
    ui.painter().line_segment(
        [
            egui::pos2(panel.left() + HEADER_PAD, panel.top() + h - 0.5),
            egui::pos2(panel.right() - HEADER_PAD, panel.top() + h - 0.5),
        ],
        Stroke::new(1.0, widgets::DIVIDER),
    );
}

/// 三个导航按钮矩形，顺序与 `NAV` 一致。
fn nav_rects(panel: Rect, layout: LayoutMode) -> [Rect; 3] {
    let mut rects = [Rect::NOTHING; 3];
    match layout {
        LayoutMode::Horizontal => {
            let size = egui::vec2(36.0, ACTION_BTN);
            let y = panel.top() + (HEADER_H_HORIZONTAL - size.y) * 0.5;
            let mut x = panel.left() + HEADER_PAD;
            for rect in &mut rects {
                *rect = Rect::from_min_size(egui::pos2(x, y), size);
                x += size.x + ACTION_GAP;
            }
        }
        LayoutMode::Vertical => {
            let gap = 6.0;
            let width = ((panel.width() - HEADER_PAD * 2.0 - gap * 2.0) / 3.0).max(1.0);
            let y = panel.top() + 52.0;
            let mut x = panel.left() + HEADER_PAD;
            for rect in &mut rects {
                *rect = Rect::from_min_size(egui::pos2(x, y), egui::vec2(width, 28.0));
                x += width + gap;
            }
        }
    }
    rects
}

/// 右对齐的三个动作按钮：刷新、设置、收起。
fn action_rects(panel: Rect, layout: LayoutMode) -> [Rect; 3] {
    let y = match layout {
        LayoutMode::Horizontal => panel.top() + (HEADER_H_HORIZONTAL - ACTION_BTN) * 0.5,
        LayoutMode::Vertical => panel.top() + 9.0,
    };
    let mut rects = [Rect::NOTHING; 3];
    let mut x = panel.right() - HEADER_PAD - ACTION_BTN;
    for rect in rects.iter_mut().rev() {
        *rect = Rect::from_min_size(egui::pos2(x, y), egui::vec2(ACTION_BTN, ACTION_BTN));
        x -= ACTION_BTN + ACTION_GAP;
    }
    rects
}

/// 时钟/日期可用区间：严格夹在导航按钮与动作按钮之间，不得侵入任何一侧。
fn header_band(panel: Rect, layout: LayoutMode) -> Rect {
    let navs = nav_rects(panel, layout);
    let actions = action_rects(panel, layout);
    let (left, top, bottom) = match layout {
        // 横向：文字与按钮同排，横向夹在导航与动作按钮之间。
        LayoutMode::Horizontal => (
            navs[2].right() + HEADER_TEXT_GAP,
            panel.top() + 6.0,
            panel.top() + HEADER_H_HORIZONTAL - 6.0,
        ),
        // 纵向：导航按钮在第二行，文字只需避开动作按钮，并停在导航行上沿之上。
        LayoutMode::Vertical => (
            panel.left() + HEADER_PAD,
            panel.top() + 6.0,
            navs[0].top() - 4.0,
        ),
    };
    let right = (actions[0].left() - HEADER_TEXT_GAP).max(left);
    Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom))
}

/// 时钟与日期各自的矩形，两者在 [`header_band`] 内上下排列。
fn header_text_rects(panel: Rect, layout: LayoutMode) -> (Rect, Rect) {
    let band = header_band(panel, layout);
    let clock_h = 24.0f32.min(band.height());
    let clock = Rect::from_min_size(band.min, egui::vec2(band.width(), clock_h));
    let date = Rect::from_min_max(
        egui::pos2(band.left(), clock.bottom()),
        egui::pos2(band.right(), (clock.bottom() + 20.0).min(band.bottom())),
    );
    (clock, date)
}

fn horizontal_header(app: &mut App, ui: &mut Ui, panel: Rect, interactive: bool) {
    let navs = nav_rects(panel, LayoutMode::Horizontal);
    for (index, (tab, icon, label)) in NAV.iter().enumerate() {
        let selected = app.island.tab == *tab;
        if widgets::icon_button(
            ui,
            navs[index],
            egui::Id::unique(("island_nav", index)),
            *icon,
            label,
            selected,
            interactive,
        ) {
            app.island.tab = *tab;
            app.island.expand();
        }
    }

    let (clock_rect, date_rect) = header_text_rects(panel, LayoutMode::Horizontal);
    widgets::trunc(
        ui,
        clock_rect,
        Align2::CENTER_CENTER,
        &clock_string(),
        FontId::proportional(17.0),
        widgets::TEXT,
    );
    widgets::trunc(
        ui,
        date_rect,
        Align2::CENTER_CENTER,
        &date_string(),
        FontId::proportional(10.0),
        widgets::FAINT,
    );

    let rects = action_rects(panel, LayoutMode::Horizontal);
    draw_actions(app, ui, rects, interactive);
}

fn vertical_header(app: &mut App, ui: &mut Ui, panel: Rect, interactive: bool) {
    let (clock_rect, date_rect) = header_text_rects(panel, LayoutMode::Vertical);
    widgets::trunc(
        ui,
        clock_rect,
        Align2::LEFT_CENTER,
        &clock_string(),
        FontId::proportional(17.0),
        widgets::TEXT,
    );
    widgets::trunc(
        ui,
        date_rect,
        Align2::LEFT_CENTER,
        &date_string(),
        FontId::proportional(10.0),
        widgets::FAINT,
    );

    let rects = action_rects(panel, LayoutMode::Vertical);
    draw_actions(app, ui, rects, interactive);

    let navs = nav_rects(panel, LayoutMode::Vertical);
    for (index, (tab, icon, label)) in NAV.iter().enumerate() {
        let selected = app.island.tab == *tab;
        if widgets::icon_button(
            ui,
            navs[index],
            egui::Id::unique(("island_nav", index)),
            *icon,
            label,
            selected,
            interactive,
        ) {
            app.island.tab = *tab;
            app.island.expand();
        }
    }
}

fn draw_actions(app: &mut App, ui: &mut Ui, rects: [Rect; 3], interactive: bool) {
    let [refresh_rect, settings_rect, collapse_rect] = rects;
    let spinning = app.fetching_cycle;
    let has_key = app.accounts.iter().any(|account| account.key.is_some());
    if refresh_button(
        ui,
        refresh_rect,
        egui::Id::unique("island_refresh"),
        spinning,
        interactive && has_key,
    ) {
        app.start_cycle(true);
    }
    if widgets::icon_button(
        ui,
        settings_rect,
        egui::Id::unique("island_settings"),
        IslandIcon::Settings,
        "设置",
        app.island.tab == IslandTab::Settings,
        interactive,
    ) {
        app.island.tab = IslandTab::Settings;
        app.island.expand();
    }
    if widgets::icon_button(
        ui,
        collapse_rect,
        egui::Id::unique("island_collapse"),
        IslandIcon::ChevronUp,
        "收起",
        false,
        interactive,
    ) {
        app.island.collapse();
    }
}

/// 刷新按钮：刷新中按时间旋转图标，其余与普通图标按钮一致。
fn refresh_button(ui: &mut Ui, rect: Rect, id: egui::Id, spinning: bool, enabled: bool) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    let painter = ui.painter().clone();
    if enabled {
        if response.is_pointer_button_down_on() {
            painter.rect_filled(rect, 8.0, Color32::from_black_alpha(23));
        } else if response.hovered() {
            painter.rect_filled(rect, 8.0, widgets::HOVER);
        }
    }
    let color = if enabled {
        widgets::TEXT
    } else {
        widgets::FAINT
    };
    if spinning {
        let angle = ui.input(|i| i.time) as f32 * 4.0;
        widgets::paint_refresh(&painter, rect.center(), 15.0, color, angle);
    } else {
        widgets::paint_icon(&painter, rect.center(), 15.0, IslandIcon::Refresh, color);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, "刷新"));
    let response = response.on_hover_text("立即刷新");
    let response = if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    };
    enabled && response.clicked()
}

// ---- 用量 --------------------------------------------------------------

fn usage_tab(app: &mut App, ui: &mut Ui, body: Rect, layout: LayoutMode, interactive: bool) {
    let snaps = snapshots(app);
    if snaps.is_empty() {
        empty_state(app, ui, body, interactive);
        return;
    }

    let mut open: Option<u64> = None;
    let mut body_ui = body_ui(ui, body, "island_usage_body");
    match layout {
        LayoutMode::Horizontal => {
            ScrollArea::horizontal()
                .auto_shrink([false, false])
                .show(&mut body_ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                    let available = body.width();
                    let height = body.height();
                    let count = snaps.len() as f32;
                    let slots = (available / COLUMN_MIN_W).floor().clamp(1.0, count);
                    let col_w = if count <= slots {
                        (available - (count - 1.0)) / count
                    } else {
                        COLUMN_MIN_W
                    };
                    let sense = if interactive {
                        Sense::click()
                    } else {
                        Sense::hover()
                    };
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        for (index, snap) in snaps.iter().enumerate() {
                            let (rect, response) =
                                ui.allocate_exact_size(egui::vec2(col_w, height), sense);
                            let response = if interactive {
                                response.on_hover_cursor(egui::CursorIcon::PointingHand)
                            } else {
                                response
                            };
                            let painter = ui.painter().clone();
                            if interactive {
                                if response.is_pointer_button_down_on() {
                                    painter.rect_filled(rect, 8.0, Color32::from_black_alpha(15));
                                } else if response.hovered() {
                                    painter.rect_filled(rect, 8.0, widgets::HOVER);
                                }
                            }
                            if index > 0 {
                                painter.line_segment(
                                    [
                                        egui::pos2(rect.left(), rect.top() + 6.0),
                                        egui::pos2(rect.left(), rect.bottom() - 6.0),
                                    ],
                                    Stroke::new(1.0, widgets::DIVIDER),
                                );
                            }
                            service_column(ui, rect, snap);
                            if interactive && response.clicked() {
                                open = Some(snap.id);
                            }
                        }
                    });
                });
        }
        LayoutMode::Vertical => {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(&mut body_ui, |ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                    let width = ui.available_width().max(1.0);
                    let sense = if interactive {
                        Sense::click()
                    } else {
                        Sense::hover()
                    };
                    for (index, snap) in snaps.iter().enumerate() {
                        if index > 0 {
                            let (divider, _) =
                                ui.allocate_exact_size(egui::vec2(width, 13.0), Sense::hover());
                            ui.painter().line_segment(
                                [
                                    egui::pos2(divider.left(), divider.center().y),
                                    egui::pos2(divider.right(), divider.center().y),
                                ],
                                Stroke::new(1.0, widgets::DIVIDER),
                            );
                        }
                        let (rect, response) =
                            ui.allocate_exact_size(egui::vec2(width, COLUMN_HEIGHT), sense);
                        let response = if interactive {
                            response.on_hover_cursor(egui::CursorIcon::PointingHand)
                        } else {
                            response
                        };
                        let painter = ui.painter().clone();
                        if interactive {
                            if response.is_pointer_button_down_on() {
                                painter.rect_filled(rect, 8.0, Color32::from_black_alpha(15));
                            } else if response.hovered() {
                                painter.rect_filled(rect, 8.0, widgets::HOVER);
                            }
                        }
                        service_column(ui, rect, snap);
                        if interactive && response.clicked() {
                            open = Some(snap.id);
                        }
                    }
                });
        }
    }

    if let Some(id) = open {
        app.open_from_island(id);
    }
}

/// 单个服务列：名称/套餐、状态、主数字、三档配额与底部槽位。
fn service_column(ui: &mut Ui, rect: Rect, snap: &ServiceSnapshot) {
    let pad = 14.0;
    let left = rect.left() + pad;
    let right = rect.right() - pad;
    let width = (right - left).max(0.0);
    let y = service_header(ui, snap, left, right, width, rect.top() + pad);
    let y = service_hero(ui, snap, left, right, width, y);

    ui.painter().line_segment(
        [egui::pos2(left, y), egui::pos2(right, y)],
        Stroke::new(1.0, widgets::DIVIDER),
    );

    let y = service_tiers(ui, snap, left, right, width, y + 9.0);
    service_footer(ui, snap, left, width, y + 6.0);
}

/// 名称、套餐标签、状态药丸与更新时间，返回下一段起点。
fn service_header(
    ui: &mut Ui,
    snap: &ServiceSnapshot,
    left: f32,
    right: f32,
    width: f32,
    mut y: f32,
) -> f32 {
    let tag_w = 30.0;
    let tag_rect = Rect::from_min_size(egui::pos2(right - tag_w, y + 1.0), egui::vec2(tag_w, 18.0));
    plan_tag(ui, tag_rect, snap.plan);
    widgets::trunc(
        ui,
        Rect::from_min_size(
            egui::pos2(left, y),
            egui::vec2((width - tag_w - 8.0).max(0.0), 22.0),
        ),
        Align2::LEFT_CENTER,
        &snap.name,
        FontId::proportional(14.5),
        widgets::TEXT,
    );
    y += 24.0;

    let status_font = FontId::proportional(9.5);
    let pill_w = widgets::measure(ui, snap.status, status_font.clone()) + 16.0;
    let pill = Rect::from_min_size(egui::pos2(left, y), egui::vec2(pill_w, 18.0));
    ui.painter()
        .rect_filled(pill, 9.0, widgets::status_fill(snap.health));
    widgets::plain(
        ui,
        pill.center(),
        Align2::CENTER_CENTER,
        snap.status,
        status_font,
        widgets::status_color(snap.health),
    );
    let pill_response = ui.interact(
        pill,
        egui::Id::unique(("island_status", snap.id)),
        Sense::hover(),
    );
    if let Some(error) = &snap.error {
        pill_response.on_hover_text(error);
    }
    let updated = if snap.cached {
        format!("{} · 缓存", snap.updated)
    } else {
        snap.updated.clone()
    };
    widgets::trunc(
        ui,
        Rect::from_min_size(
            egui::pos2(pill.right() + 8.0, y),
            egui::vec2((right - pill.right() - 8.0).max(0.0), 18.0),
        ),
        Align2::RIGHT_CENTER,
        &updated,
        FontId::proportional(9.5),
        widgets::FAINT,
    );
    y + 26.0
}

/// 主数字、已用/剩余、进度条与重置行，返回下一段起点。
fn service_hero(
    ui: &mut Ui,
    snap: &ServiceSnapshot,
    left: f32,
    right: f32,
    width: f32,
    mut y: f32,
) -> f32 {
    let hero = snap.hero_index.and_then(|index| snap.meters.get(index));
    let hero_font = FontId::proportional(30.0);
    let hero_text = hero
        .map(|meter| format!("{}%", meter.used_percent))
        .unwrap_or_else(|| "—".to_string());
    widgets::plain(
        ui,
        egui::pos2(left, y + 17.0),
        Align2::LEFT_CENTER,
        &hero_text,
        hero_font.clone(),
        widgets::TEXT,
    );
    let hero_w = widgets::measure(ui, &hero_text, hero_font);
    widgets::plain(
        ui,
        egui::pos2(left + hero_w + 6.0, y + 22.0),
        Align2::LEFT_CENTER,
        "已用",
        FontId::proportional(10.0),
        widgets::MUTED,
    );
    // 「剩余 N%」右对齐，但必须让出主数字的位置：列宽不足时截断而不是压到主数字上。
    if let Some(hero) = hero {
        let min_left = left + hero_w + 30.0;
        if right - min_left > 20.0 {
            widgets::trunc(
                ui,
                Rect::from_min_max(egui::pos2(min_left, y + 8.0), egui::pos2(right, y + 28.0)),
                Align2::RIGHT_CENTER,
                &format!("剩余 {}%", hero.remaining_percent),
                FontId::proportional(11.0),
                widgets::status_color(hero.health),
            );
        }
    }
    y += 36.0;

    let bar = Rect::from_min_size(egui::pos2(left, y), egui::vec2(width, 5.0));
    widgets::progress(ui.painter(), bar, hero);
    y += 12.0;

    let reset_text = match hero {
        Some(meter) if snap.meters.len() == 3 => format!(
            "{} · 本期剩余 {} 天",
            meter.reset_text, snap.meters[2].reset_days
        ),
        Some(meter) => meter.reset_text.clone(),
        None => snap.status.to_string(),
    };
    widgets::trunc(
        ui,
        Rect::from_min_size(egui::pos2(left, y), egui::vec2(width, 14.0)),
        Align2::LEFT_CENTER,
        &reset_text,
        FontId::proportional(10.0),
        widgets::MUTED,
    );
    y + 18.0
}

/// 三档配额行，返回底部槽位起点。
fn service_tiers(
    ui: &mut Ui,
    snap: &ServiceSnapshot,
    left: f32,
    right: f32,
    width: f32,
    mut y: f32,
) -> f32 {
    for (index, fallback) in TIER_LABELS.iter().enumerate() {
        let meter = snap.meters.get(index);
        let label = meter.map_or(*fallback, |meter| meter.label);
        let text = meter
            .map(|meter| format!("{}%", meter.used_percent))
            .unwrap_or_else(|| "—".to_string());
        widgets::plain(
            ui,
            egui::pos2(left, y + 7.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(10.5),
            widgets::MUTED,
        );
        // 右侧数值止于右边距，宽度不足时截断，绝不越过档位标签。
        widgets::trunc(
            ui,
            Rect::from_min_max(
                egui::pos2((right - 60.0).max(left + 40.0), y),
                egui::pos2(right, y + 14.0),
            ),
            Align2::RIGHT_CENTER,
            &text,
            FontId::proportional(10.5),
            widgets::TEXT,
        );
        let bar = Rect::from_min_size(egui::pos2(left, y + 14.5), egui::vec2(width, 3.5));
        widgets::progress(ui.painter(), bar, meter);
        y += 24.0;
    }
    y
}

/// 底部三列：今日 Token / 近 7 日 / 费用；接口未提供的槽位显示 `—`。
fn service_footer(ui: &mut Ui, snap: &ServiceSnapshot, left: f32, width: f32, y: f32) {
    let entries = [
        (
            "今日 Token",
            snap.today_tokens
                .map(format_tokens)
                .unwrap_or_else(|| "—".to_string()),
        ),
        (
            "近 7 日",
            snap.week_tokens
                .map(format_tokens)
                .unwrap_or_else(|| "—".to_string()),
        ),
        (
            "费用",
            snap.today_cost
                .or(snap.week_cost)
                .map(format_cost)
                .unwrap_or_else(|| "—".to_string()),
        ),
    ];
    let col_w = width / 3.0;
    let value_font = FontId::proportional(10.5);
    for (index, (label, value)) in entries.iter().enumerate() {
        let cx = left + col_w * (index as f32 + 0.5);
        widgets::plain(
            ui,
            egui::pos2(cx, y + 4.0),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(8.5),
            widgets::FAINT,
        );
        widgets::plain(
            ui,
            egui::pos2(cx, y + 19.0),
            Align2::CENTER_CENTER,
            value,
            value_font.clone(),
            widgets::MUTED,
        );
    }
}

// ---- 账户 --------------------------------------------------------------

fn accounts_tab(app: &mut App, ui: &mut Ui, body: Rect, interactive: bool) {
    let snaps = snapshots(app);
    if snaps.is_empty() {
        empty_state(app, ui, body, interactive);
        return;
    }

    let mut open: Option<u64> = None;
    let mut body_ui = body_ui(ui, body, "island_accounts_body");
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut body_ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
            let width = ui.available_width().max(1.0);
            let sense = if interactive {
                Sense::click()
            } else {
                Sense::hover()
            };
            for (index, snap) in snaps.iter().enumerate() {
                let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 58.0), sense);
                let response = if interactive {
                    response.on_hover_cursor(egui::CursorIcon::PointingHand)
                } else {
                    response
                };
                let painter = ui.painter().clone();
                if interactive && response.hovered() {
                    painter.rect_filled(rect, 8.0, widgets::HOVER);
                }
                if index > 0 {
                    painter.line_segment(
                        [
                            egui::pos2(rect.left(), rect.top()),
                            egui::pos2(rect.right(), rect.top()),
                        ],
                        Stroke::new(1.0, widgets::DIVIDER),
                    );
                }
                account_row(ui, rect, snap);
                if interactive && response.clicked() {
                    open = Some(snap.id);
                }
            }
        });

    if let Some(id) = open {
        app.open_from_island(id);
    }
}

fn account_row(ui: &mut Ui, rect: Rect, snap: &ServiceSnapshot) {
    let left = rect.left() + 14.0;
    let right = rect.right() - 14.0;
    let top_line = rect.top() + 17.0;
    let second_line = rect.top() + 39.0;

    ui.painter().circle_filled(
        egui::pos2(left + 3.5, top_line),
        3.5,
        widgets::status_color(snap.health),
    );

    let tag_w = 30.0;
    let tag_rect = Rect::from_min_size(
        egui::pos2(right - tag_w, top_line - 9.0),
        egui::vec2(tag_w, 18.0),
    );
    plan_tag(ui, tag_rect, snap.plan);

    // 顶行从右到左依次是：套餐标签、剩余数值、「剩余」小字、账户名。
    // 数值与名称都必须止于各自右侧邻居，否则长数值会压到标签上。
    let value_font = FontId::proportional(14.0);
    let remaining = snaps_remaining(snap);
    let remaining_text = remaining
        .map(|percent| format!("{percent}%"))
        .unwrap_or_else(|| "—".to_string());
    let value_w = widgets::measure(ui, &remaining_text, value_font.clone());
    let value_right = (tag_rect.left() - 8.0).max(left + 14.0);
    let value_left = (value_right - value_w).max(left + 14.0);
    widgets::trunc(
        ui,
        Rect::from_min_max(
            egui::pos2(value_left, top_line - 11.0),
            egui::pos2(value_right, top_line + 11.0),
        ),
        Align2::RIGHT_CENTER,
        &remaining_text,
        value_font,
        widgets::status_color(snap.health),
    );

    let unit_font = FontId::proportional(8.5);
    let unit_w = widgets::measure(ui, "剩余", unit_font.clone());
    let unit_right = (value_left - 6.0).max(left + 14.0);
    let unit_left = (unit_right - unit_w).max(left + 14.0);
    widgets::trunc(
        ui,
        Rect::from_min_max(
            egui::pos2(unit_left, top_line - 8.0),
            egui::pos2(unit_right, top_line + 8.0),
        ),
        Align2::RIGHT_CENTER,
        "剩余",
        unit_font,
        widgets::FAINT,
    );

    let name_right = (unit_left - 10.0).max(left + 14.0);
    widgets::trunc(
        ui,
        Rect::from_min_max(
            egui::pos2(left + 14.0, top_line - 11.0),
            egui::pos2(name_right, top_line + 11.0),
        ),
        Align2::LEFT_CENTER,
        &snap.name,
        FontId::proportional(13.0),
        widgets::TEXT,
    );

    let reset_text = snap
        .meters
        .get(2)
        .map(|meter| format!("{} 天后重置", meter.reset_days))
        .unwrap_or_else(|| "暂无重置".to_string());
    let line = format!("{} · {}", reset_text, snap.updated);
    widgets::trunc(
        ui,
        Rect::from_min_max(
            egui::pos2(left + 14.0, second_line - 10.0),
            egui::pos2(right, second_line + 10.0),
        ),
        Align2::LEFT_CENTER,
        &line,
        FontId::proportional(9.5),
        widgets::MUTED,
    );
}

// ---- 同步 --------------------------------------------------------------

fn sync_tab(app: &mut App, ui: &mut Ui, body: Rect, interactive: bool) {
    let secs = app.seconds_until_refresh();
    let latest = app
        .accounts
        .iter()
        .filter_map(|account| account.last_updated)
        .max()
        .map(|dt| dt.format("%H:%M:%S").to_string())
        .unwrap_or_else(|| "—".to_string());
    let errors: Vec<(String, String)> = app
        .accounts
        .iter()
        .filter_map(|account| {
            account
                .error
                .as_ref()
                .map(|error| (account.name.clone(), error.clone()))
        })
        .take(3)
        .collect();

    let left = body.left();
    let right = body.right();
    let countdown = format!("{secs}s");
    let countdown_font = FontId::proportional(30.0);
    widgets::plain(
        ui,
        egui::pos2(left, body.top() + 26.0),
        Align2::LEFT_CENTER,
        &countdown,
        countdown_font.clone(),
        widgets::TEXT,
    );
    let countdown_w = widgets::measure(ui, &countdown, countdown_font);
    widgets::plain(
        ui,
        egui::pos2(left + countdown_w + 8.0, body.top() + 32.0),
        Align2::LEFT_CENTER,
        "后自动刷新",
        FontId::proportional(10.5),
        widgets::MUTED,
    );

    let mut y = body.top() + 58.0;
    if app.fetching_cycle {
        widgets::plain(
            ui,
            egui::pos2(left, y),
            Align2::LEFT_CENTER,
            "正在刷新…",
            FontId::proportional(14.0),
            widgets::ACCENT,
        );
        y += 24.0;
    }
    widgets::plain(
        ui,
        egui::pos2(left, y),
        Align2::LEFT_CENTER,
        &format!("最近成功更新 {latest}"),
        FontId::proportional(10.5),
        widgets::MUTED,
    );
    y += 26.0;

    for (name, error) in &errors {
        let line = format!("{name}：{error}");
        widgets::trunc(
            ui,
            Rect::from_min_size(egui::pos2(left, y), egui::vec2(body.width(), 16.0)),
            Align2::LEFT_CENTER,
            &line,
            FontId::proportional(9.5),
            widgets::DANGER,
        );
        y += 18.0;
    }

    let button = Rect::from_min_size(
        egui::pos2(left, body.bottom() - 30.0 - 36.0),
        egui::vec2((right - left).min(160.0), 36.0),
    );
    if action(
        ui,
        button,
        egui::Id::unique("island_refresh_now"),
        "立即刷新",
        true,
        interactive,
    ) {
        app.start_cycle(true);
    }

    widgets::plain(
        ui,
        egui::pos2(left, body.bottom() - 8.0),
        Align2::LEFT_CENTER,
        "每 60 秒自动刷新 · Token / 费用待接口提供",
        FontId::proportional(9.0),
        widgets::FAINT,
    );
}

// ---- 设置 --------------------------------------------------------------

fn settings_tab(app: &mut App, ui: &mut Ui, body: Rect, interactive: bool) {
    let left = body.left();
    let right = body.right();
    let mut y = body.top() + 4.0;

    let enabled = app.config.island_enabled;
    row_labels(ui, left, y, "灵动岛", "显示置顶用量胶囊");
    let switch_rect = Rect::from_min_size(
        egui::pos2(right - 38.0, y + (52.0 - 22.0) * 0.5),
        egui::vec2(38.0, 22.0),
    );
    if switch(
        ui,
        switch_rect,
        egui::Id::unique("island_enabled_switch"),
        enabled,
        "灵动岛",
        interactive,
    ) {
        app.set_island_enabled(!enabled);
    }
    y += 52.0;

    row_labels(ui, left, y, "停靠位置", "");
    let btn = 32.0;
    let gap = 4.0;
    let mut x = right - (btn * 4.0 + gap * 3.0);
    let btn_y = y + (56.0 - 28.0) * 0.5;
    for anchor in IslandAnchor::ALL {
        let rect = Rect::from_min_size(egui::pos2(x, btn_y), egui::vec2(btn, 28.0));
        let (icon, label) = dock_icon(anchor);
        let selected = app.config.island_anchor == anchor;
        if widgets::icon_button(
            ui,
            rect,
            egui::Id::unique(("island_dock", anchor.label())),
            icon,
            label,
            selected,
            interactive,
        ) {
            app.set_island_anchor(anchor);
        }
        x += btn + gap;
    }
    y += 56.0;

    let auto_collapse = app.config.island_auto_collapse;
    row_labels(ui, left, y, "自动收起", "鼠标离开后自动收起");
    let switch_rect = Rect::from_min_size(
        egui::pos2(right - 38.0, y + (52.0 - 22.0) * 0.5),
        egui::vec2(38.0, 22.0),
    );
    if switch(
        ui,
        switch_rect,
        egui::Id::unique("island_auto_collapse_switch"),
        auto_collapse,
        "自动收起",
        interactive,
    ) {
        app.set_island_auto_collapse(!auto_collapse);
    }
    y += 52.0;

    let button = Rect::from_min_size(egui::pos2(left, y + 4.0), egui::vec2(right - left, 36.0));
    if action(
        ui,
        button,
        egui::Id::unique("island_open_main"),
        "打开主窗口",
        false,
        interactive,
    ) {
        app.focus_main_window();
    }

    widgets::plain(
        ui,
        egui::pos2(left, body.bottom() - 8.0),
        Align2::LEFT_CENTER,
        "配置自动保存到 config.json",
        FontId::proportional(9.0),
        widgets::FAINT,
    );
}

fn row_labels(ui: &mut Ui, left: f32, y: f32, title: &str, subtitle: &str) {
    widgets::plain(
        ui,
        egui::pos2(left, y + 16.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.0),
        widgets::TEXT,
    );
    if !subtitle.is_empty() {
        widgets::plain(
            ui,
            egui::pos2(left, y + 34.0),
            Align2::LEFT_CENTER,
            subtitle,
            FontId::proportional(9.5),
            widgets::MUTED,
        );
    }
}

fn dock_icon(anchor: IslandAnchor) -> (IslandIcon, &'static str) {
    match anchor {
        IslandAnchor::Top => (IslandIcon::DockTop, "停靠顶部"),
        IslandAnchor::Left => (IslandIcon::DockLeft, "停靠左侧"),
        IslandAnchor::Right => (IslandIcon::DockRight, "停靠右侧"),
        IslandAnchor::Bottom => (IslandIcon::DockBottom, "停靠底部"),
    }
}

// ---- 通用 --------------------------------------------------------------

fn snapshots(app: &App) -> Vec<ServiceSnapshot> {
    data::snapshots(&app.accounts)
}

fn snaps_remaining(snap: &ServiceSnapshot) -> Option<u8> {
    snap.meters
        .iter()
        .map(|meter| meter.remaining_percent)
        .min()
}

fn format_tokens(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 4);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.push_str(" tok");
    out
}

fn format_cost(value: f64) -> String {
    format!("${value:.2}")
}

fn clock_string() -> String {
    Local::now().format("%H:%M").to_string()
}

fn date_string() -> String {
    let now = Local::now();
    let weekday = WEEKDAYS[now.weekday().num_days_from_monday() as usize];
    format!("{}月{}日 {}", now.month(), now.day(), weekday)
}

fn plan_tag(ui: &mut Ui, rect: Rect, plan: &str) {
    let painter = ui.painter().clone();
    painter.rect_filled(rect, 6.0, Color32::from_rgba_unmultiplied(10, 132, 255, 26));
    widgets::plain(
        ui,
        rect.center(),
        Align2::CENTER_CENTER,
        plan,
        FontId::proportional(9.0),
        widgets::ACCENT,
    );
}

/// 面板主体专用子 Ui，带固定 id 以保证 ScrollArea 状态跨帧稳定。
fn body_ui(ui: &mut Ui, rect: Rect, salt: &str) -> Ui {
    ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .id_salt(salt)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    )
}

fn empty_state(app: &mut App, ui: &mut Ui, body: Rect, interactive: bool) {
    let center = body.center();
    widgets::plain(
        ui,
        egui::pos2(center.x, center.y - 26.0),
        Align2::CENTER_CENTER,
        "还没有账户",
        FontId::proportional(15.0),
        widgets::TEXT,
    );
    widgets::plain(
        ui,
        egui::pos2(center.x, center.y),
        Align2::CENTER_CENTER,
        "在主窗口点击「+ 添加账户」开始监控",
        FontId::proportional(10.5),
        widgets::MUTED,
    );
    let rect = Rect::from_center_size(
        egui::pos2(center.x, center.y + 36.0),
        egui::vec2(120.0, 32.0),
    );
    if action(
        ui,
        rect,
        egui::Id::unique("island_open_main_empty"),
        "打开主窗口",
        true,
        interactive,
    ) {
        app.focus_main_window();
    }
}

/// 主按钮；`enabled == false` 时只画静态外观，避免形变动画期间被误点。
fn action(
    ui: &mut Ui,
    rect: Rect,
    id: egui::Id,
    label: &str,
    primary: bool,
    enabled: bool,
) -> bool {
    if enabled {
        return widgets::action_button(ui, rect, id, label, primary);
    }
    let painter = ui.painter().clone();
    let (fill, color) = if primary {
        (widgets::ACCENT, Color32::WHITE)
    } else {
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, 140),
            widgets::TEXT,
        )
    };
    painter.rect_filled(rect, 9.0, fill);
    if !primary {
        painter.rect_stroke(
            rect,
            9.0,
            Stroke::new(1.0, widgets::DIVIDER),
            StrokeKind::Inside,
        );
    }
    widgets::plain(
        ui,
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.5),
        color,
    );
    false
}

/// 开关；`enabled == false` 时只画静态外观。
fn switch(ui: &mut Ui, rect: Rect, id: egui::Id, on: bool, label: &str, enabled: bool) -> bool {
    if enabled {
        return widgets::switch(ui, rect, id, on, label);
    }
    let painter = ui.painter().clone();
    let track = if on {
        widgets::ACCENT
    } else {
        Color32::from_rgba_unmultiplied(120, 120, 128, 72)
    };
    painter.rect_filled(rect, rect.height() * 0.5, track);
    let radius = rect.height() * 0.5 - 3.0;
    let cx = if on {
        rect.right() - rect.height() * 0.5
    } else {
        rect.left() + rect.height() * 0.5
    };
    painter.circle_filled(egui::pos2(cx, rect.center().y), radius, Color32::WHITE);
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 头部文字矩形必须完整落在面板内，且不碰导航、动作按钮与纵向的导航行。
    #[test]
    fn header_text_never_overlaps_buttons() {
        let cases = (320..=519)
            .step_by(20)
            .map(|width| (LayoutMode::Vertical, width as f32))
            .chain(
                (520..=700)
                    .step_by(20)
                    .map(|width| (LayoutMode::Horizontal, width as f32)),
            );

        for (layout, width) in cases {
            let panel = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 352.0));
            let (clock, date) = header_text_rects(panel, layout);
            for rect in [clock, date] {
                assert!(
                    panel.contains(rect.min) && panel.contains(rect.max),
                    "{layout:?} {width}: 头部文字越出面板"
                );
                assert!(
                    rect.width() > 0.0,
                    "{layout:?} {width}: 头部文字可用宽度为零"
                );
            }

            let mut blockers: Vec<Rect> = nav_rects(panel, layout).to_vec();
            blockers.extend(action_rects(panel, layout));
            for (name, rect) in [("时钟", clock), ("日期", date)] {
                for blocker in &blockers {
                    assert!(
                        !rect.intersects(*blocker),
                        "{layout:?} {width}: {name} 与按钮 {blocker:?} 相交"
                    );
                }
            }

            if layout == LayoutMode::Vertical {
                let navs = nav_rects(panel, layout);
                let nav_row = Rect::from_min_max(
                    egui::pos2(panel.left() + HEADER_PAD, navs[0].top()),
                    egui::pos2(panel.right() - HEADER_PAD, navs[0].bottom()),
                );
                assert!(
                    !date.intersects(nav_row),
                    "{width}: 日期压到导航行 {nav_row:?} 上"
                );
            }
        }
    }
}
