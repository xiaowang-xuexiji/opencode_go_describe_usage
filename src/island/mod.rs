//! 灵动岛：置顶无边框透明视口的宿主、展开/收起状态与悬停状态机。
//!
//! 尺寸与位置只在首帧写进 [`ViewportBuilder`]，之后全部由
//! [`egui::ViewportCommand`] 控制：`show_viewport_immediate` 会把 builder 与上一帧
//! 的 patch 逐项比较，如果每帧都按当前状态重传尺寸，收起动画会在下一帧被立即
//! 改回小窗，胶囊内容因此被裁切。

pub mod data;
pub mod geometry;
pub mod panels;
pub mod platform;
pub mod widgets;

use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui::ViewportBuilder;

use crate::app::App;

pub const ISLAND_TITLE: &str = "OpenCode Go 灵动岛";

/// 灵动岛视口 ID；主窗口隐藏到托盘时需要同时控制该视口。
pub fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("usage_island")
}

/// 展开面板的四个页签，与外部只读状态对应。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IslandTab {
    Usage,
    Accounts,
    Sync,
    Settings,
}

/// 灵动岛的内存状态；配置字段仍在 [`crate::config::Config`]。
pub struct IslandState {
    pub tab: IslandTab,
    pub expanded: bool,
    builder_initialized: bool,
    hwnd: Option<isize>,
    window_prepared: bool,
    hover_started: Option<Instant>,
    hover_requires_exit: bool,
}

impl Default for IslandState {
    fn default() -> Self {
        Self {
            tab: IslandTab::Usage,
            expanded: false,
            builder_initialized: false,
            hwnd: None,
            window_prepared: false,
            hover_started: None,
            hover_requires_exit: false,
        }
    }
}

impl IslandState {
    /// 展开面板；所有页签都受「自动收起」约束，鼠标离开后统一收起。
    pub fn expand(&mut self) {
        self.expanded = true;
        self.hover_started = None;
    }

    /// 收起为胶囊，并要求指针先离开再允许悬停展开。
    pub fn collapse(&mut self) {
        self.expanded = false;
        self.hover_started = None;
        self.hover_requires_exit = true;
    }

    /// 关闭灵动岛时清空全部内存状态，再次开启从顶部胶囊重新开始。
    pub fn reset(&mut self) {
        self.collapse();
        self.tab = IslandTab::Usage;
        self.builder_initialized = false;
        self.hwnd = None;
        self.window_prepared = false;
    }
}

/// 每帧调用：定位/准备窗口、跑动画与悬停状态机、绘制面板。
pub fn show(app: &mut App, ctx: &egui::Context) {
    let fallback = ctx.input(|i| {
        i.viewport()
            .monitor_size
            .unwrap_or(egui::vec2(1280.0, 720.0))
    });
    let work = platform::work_area(app.root_hwnd, fallback);
    let anchor = app.config.island_anchor;
    // 收起胶囊的环数（含月度额度已用尽的账户）决定尺寸，环数上限 5。
    let rings = data::collapsed_rings(&app.accounts);
    let collapsed = geometry::collapsed_size(anchor, rings.len());
    // 左右停靠时环形列表竖排，上下停靠时横排。
    let vertical = anchor.is_side();
    let expanded = geometry::expanded_panel_size(work.size());
    // 布局只看目标展开尺寸，避免形变中途在横向/纵向之间来回跳变。
    let layout = geometry::layout_mode(expanded);
    let initial_window = geometry::window_size(if app.island.expanded {
        expanded
    } else {
        collapsed
    });
    let initial_pos = geometry::window_position(anchor, work, initial_window);

    let mut builder = ViewportBuilder::default()
        .with_title(ISLAND_TITLE)
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(false)
        .with_active(false)
        .with_close_button(false)
        .with_minimize_button(false)
        .with_maximize_button(false)
        .with_always_on_top();

    // 尺寸与位置只在创建时写一次；之后由 ViewportCommand 驱动动画。
    if !app.island.builder_initialized {
        builder = builder
            .with_inner_size(initial_window)
            .with_position(initial_pos);
    }

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        if app.island.hwnd.is_none() {
            app.island.hwnd = platform::find_window(ISLAND_TITLE);
        }
        if let Some(hwnd) = app.island.hwnd {
            if !app.island.window_prepared {
                platform::prepare_window(hwnd);
                app.island.window_prepared = true;
            }
        }

        if ui.input(|i| i.viewport().close_requested()) {
            app.set_island_enabled(false);
            return;
        }
        if app.island.expanded && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.island.collapse();
        }

        let actual = ui.input(|i| {
            i.viewport()
                .inner_rect
                .map(|r| r.size())
                .unwrap_or(initial_window)
        });
        let t = ui.ctx().animate_bool_with_time_and_easing(
            egui::Id::unique("island_morph"),
            app.island.expanded,
            0.24,
            egui::emath::easing::cubic_out,
        );
        let panel = egui::vec2(
            collapsed.x + (expanded.x - collapsed.x) * t,
            collapsed.y + (expanded.y - collapsed.y) * t,
        );
        let rect = geometry::panel_rect(anchor, actual, panel);
        // 排版始终用端点尺寸，动画期间只被面板矩形裁剪，避免文字与列宽重排。
        let expanded_rect = geometry::panel_rect(anchor, actual, expanded);
        let collapsed_rect = geometry::panel_rect(anchor, actual, collapsed);
        // 悬停判定同样用端点尺寸：展开时窗口先变大、面板随后才长到目标宽度，
        // 用形变中的矩形会把仍停在胶囊中心的指针判成离开，触发一次
        // 「刚展开就收起」。收起时端点即胶囊，指针离开就立即收起。
        let hover_rect = if app.island.expanded {
            expanded_rect
        } else {
            collapsed_rect
        };
        let inside = ui.input(|i| {
            i.pointer
                .hover_pos()
                .is_some_and(|p| hover_rect.expand(6.0).contains(p))
        });

        if app.config.island_auto_collapse {
            if inside {
                if !app.island.hover_requires_exit {
                    if app.island.hover_started.is_none() {
                        app.island.hover_started = Some(Instant::now());
                        ui.ctx().request_repaint_after(Duration::from_millis(140));
                    } else if app
                        .island
                        .hover_started
                        .is_some_and(|started| started.elapsed() >= Duration::from_millis(140))
                        && !app.island.expanded
                    {
                        app.island.expand();
                    }
                }
            } else {
                // 指针离开立即收起，不等待也不区分页签。
                app.island.hover_started = None;
                app.island.hover_requires_exit = false;
                if app.island.expanded {
                    app.island.collapse();
                }
            }
        }

        let expanded_window = geometry::window_size(expanded);
        let collapsed_window = geometry::window_size(collapsed);
        let target_window = if app.island.expanded || t > 0.01 {
            expanded_window
        } else {
            collapsed_window
        };
        if (actual.x - target_window.x).abs() > 1.5 || (actual.y - target_window.y).abs() > 1.5 {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::InnerSize(target_window));
        }
        let target_pos = geometry::window_position(anchor, work, target_window);
        if let Some(outer) = ui.input(|i| i.viewport().outer_rect.map(|r| r.min)) {
            if (outer.x - target_pos.x).abs() > 1.0 || (outer.y - target_pos.y).abs() > 1.0 {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::OuterPosition(target_pos));
            }
        }

        let painter = ui.painter().clone();
        widgets::glass(&painter, rect, widgets::panel_radius(t));
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));

        if app.island.expanded {
            let pill_alpha = (1.0 - t).powi(2);
            if pill_alpha > 0.01 {
                ui.set_opacity(pill_alpha);
                panels::draw_collapsed(app, ui, collapsed_rect, vertical, &rings);
                ui.set_opacity(1.0);
            }
            ui.set_opacity(t.powi(2));
            panels::draw(app, ui, expanded_rect, layout, t > 0.85);
            ui.set_opacity(1.0);
        } else {
            ui.set_opacity(1.0 - t);
            panels::draw_collapsed(app, ui, collapsed_rect, vertical, &rings);
            ui.set_opacity(1.0);
        }

        if t < 0.15 && !app.island.expanded {
            // 无障碍标签同时转述环形进度：账户名 + 月度剩余百分比。
            let mut label = String::from("打开灵动岛");
            for ring in &rings {
                label.push_str(&format!(" · {} {}%", ring.name, ring.remaining_percent));
            }
            let response = ui.interact(rect, egui::Id::unique("island_pill"), egui::Sense::click());
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.clicked() {
                app.island.expand();
            }
        }
    });

    // 设置页可能在闭包里关闭灵动岛并触发 reset()，此时保持未初始化以便重开时重新定位。
    if app.config.island_enabled {
        app.island.builder_initialized = true;
    }
}
