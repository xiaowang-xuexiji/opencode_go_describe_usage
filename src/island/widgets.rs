//! 灵动岛的视觉基础：浅色玻璃调色板、文本绘制、进度条与矢量图标。
//!
//! 调色板固定为浅色，独立于主窗口的深色主题；所有组件都直接自绘，
//! 不使用 egui 默认样式，以便精确控制胶囊与展开面板的观感。

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, Id, Painter, Pos2, Rect, Sense, Stroke,
    StrokeKind, Ui, Vec2,
};
use std::f32::consts::FRAC_PI_2;

use crate::island::data::{MeterView, ServiceHealth};

pub const TEXT: Color32 = Color32::from_rgb(0x1D, 0x1D, 0x1F);
pub const MUTED: Color32 = Color32::from_rgb(0x6E, 0x6E, 0x73);
pub const FAINT: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x93);
pub const ACCENT: Color32 = Color32::from_rgb(0x0A, 0x84, 0xFF);
pub const SUCCESS: Color32 = Color32::from_rgb(0x24, 0x8A, 0x3D);
pub const WARNING: Color32 = Color32::from_rgb(0xB2, 0x50, 0x00);
pub const DANGER: Color32 = Color32::from_rgb(0xD7, 0x00, 0x15);
pub const DIVIDER: Color32 = Color32::from_rgba_unmultiplied_const(60, 60, 67, 26);
pub const TRACK: Color32 = Color32::from_rgba_unmultiplied_const(120, 120, 128, 38);
pub const HOVER: Color32 = Color32::from_rgba_unmultiplied_const(120, 120, 128, 18);
pub const GLASS_FILL: Color32 = Color32::from_rgba_unmultiplied_const(249, 250, 252, 218);

/// 同色异透明度，用于状态药丸底与按下反馈。
fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

// ---- 文本 --------------------------------------------------------------

/// 单行文本宽度；颜色对排版宽度无影响，用白色测量。
pub fn measure(ui: &Ui, text: &str, font: FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, Color32::WHITE)
        .size()
        .x
}

/// 在 `rect` 内按 `align` 放置单行文本，超宽时用 `…` 截断。
pub fn trunc(ui: &Ui, rect: Rect, align: Align2, text: &str, font: FontId, color: Color32) {
    trunc_at(ui.painter(), rect, align, text, font, color);
}

pub fn trunc_at(
    painter: &Painter,
    rect: Rect,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) {
    if text.is_empty() || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let full = painter
        .layout_no_wrap(text.to_owned(), font.clone(), color)
        .size()
        .x;
    if full <= rect.width() {
        paint_text(painter, rect, align, text, font, color);
        return;
    }
    // 从尾部逐字裁掉，直到带省略号后能放进矩形。
    let mut cut = text.len();
    let mut label = String::with_capacity(text.len() + 3);
    loop {
        label.clear();
        label.push_str(&text[..cut]);
        label.push('…');
        if cut == 0
            || painter
                .layout_no_wrap(label.clone(), font.clone(), color)
                .size()
                .x
                <= rect.width()
        {
            break;
        }
        cut = text[..cut]
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index);
    }
    paint_text(painter, rect, align, &label, font, color);
}

pub fn plain(ui: &Ui, center: Pos2, align: Align2, text: &str, font: FontId, color: Color32) {
    if !text.is_empty() {
        ui.painter().text(center, align, text, font, color);
    }
}

fn paint_text(
    painter: &Painter,
    rect: Rect,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let galley = painter.layout_no_wrap(text.to_owned(), font, color);
    let size = galley.size();
    let x = rect.left() + (rect.width() - size.x) * align.x().to_factor();
    let y = rect.top() + (rect.height() - size.y) * align.y().to_factor();
    painter
        .with_clip_rect(rect)
        .galley(Pos2::new(x, y), galley, color);
}

// ---- 玻璃与进度 --------------------------------------------------------

fn radius_offset(radius: CornerRadius, delta: f32) -> CornerRadius {
    let shift = |value: u8| (value as f32 + delta).max(0.0).round() as u8;
    CornerRadius {
        nw: shift(radius.nw),
        ne: shift(radius.ne),
        sw: shift(radius.sw),
        se: shift(radius.se),
    }
}

/// 绘制式浅色玻璃：多层柔和阴影 + 半透明填充 + 内高光与外描边。
pub fn glass(painter: &Painter, rect: Rect, radius: CornerRadius) {
    // 逐层外扩的阴影替代系统阴影：原生 acrylic 会作用在整个矩形窗口上，圆角外会出现色块。
    for step in 1..=8 {
        let grow = step as f32 * 1.8;
        let shadow = Color32::from_rgba_unmultiplied(15, 23, 42, 2);
        painter.rect_filled(rect.expand(grow), radius_offset(radius, grow), shadow);
    }

    painter.rect(rect, radius, GLASS_FILL, Stroke::NONE, StrokeKind::Inside);
    painter.rect(
        rect.shrink(0.5),
        radius_offset(radius, -0.5),
        Color32::TRANSPARENT,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 120)),
        StrokeKind::Inside,
    );
    painter.rect(
        rect,
        radius,
        Color32::TRANSPARENT,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(15, 23, 42, 26)),
        StrokeKind::Outside,
    );
    let highlight = Color32::from_rgba_unmultiplied(255, 255, 255, 140);
    painter.line_segment(
        [
            Pos2::new(rect.left() + radius.nw as f32, rect.top() + 1.0),
            Pos2::new(rect.right() - radius.ne as f32, rect.top() + 1.0),
        ],
        Stroke::new(1.0, highlight),
    );
}

pub fn progress(painter: &Painter, rect: Rect, meter: Option<&MeterView>) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let radius = rect.height() * 0.5;
    painter.rect_filled(rect, radius, TRACK);

    let (ratio, color) = match meter {
        Some(meter) => (
            meter.used_percent as f32 / 100.0,
            status_color(meter.health),
        ),
        // 无数据时的占位填充，提示这一槽位存在但尚未取到数值。
        None => (0.18, with_alpha(FAINT, 102)),
    };
    let width = rect.width() * ratio.clamp(0.0, 1.0);
    if width <= 0.0 {
        return;
    }
    let fill = Rect::from_min_size(rect.min, Vec2::new(width, rect.height()));
    painter.rect_filled(fill, radius, color);
}

/// 环形进度：轨道 + 从 12 点方向顺时针 `fraction` 的圆弧。
pub fn ring(painter: &Painter, center: Pos2, radius: f32, fraction: f32, color: Color32) {
    if radius <= 0.0 {
        return;
    }
    const SEGMENTS: usize = 40;
    painter.circle_stroke(center, radius, Stroke::new(2.5, TRACK));

    let fraction = fraction.clamp(0.0, 1.0);
    if fraction <= 0.0 {
        return;
    }
    if fraction >= 0.999 {
        painter.circle_stroke(center, radius, Stroke::new(2.5, color));
        return;
    }

    let start = -FRAC_PI_2;
    let sweep = fraction * 4.0 * FRAC_PI_2;
    let points: Vec<Pos2> = (0..=SEGMENTS)
        .map(|step| {
            let angle = start + sweep * step as f32 / SEGMENTS as f32;
            center + Vec2::angled(angle) * radius
        })
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(2.5, color)));
}

pub fn status_color(health: ServiceHealth) -> Color32 {
    match health {
        ServiceHealth::Ok => SUCCESS,
        ServiceHealth::Warning => WARNING,
        ServiceHealth::Limited | ServiceHealth::Offline => DANGER,
        ServiceHealth::Pending => FAINT,
    }
}

pub fn status_fill(health: ServiceHealth) -> Color32 {
    with_alpha(status_color(health), 30)
}

// ---- 图标 --------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum IslandIcon {
    Gauge,
    Accounts,
    Sync,
    Settings,
    Refresh,
    DockTop,
    DockLeft,
    DockRight,
    DockBottom,
    ChevronUp,
    ChevronDown,
}

pub fn paint_icon(painter: &Painter, center: Pos2, size: f32, icon: IslandIcon, color: Color32) {
    let scale = size / 18.0;
    let point = |x: f32, y: f32| center + Vec2::new(x, y) * scale;
    let stroke = Stroke::new(1.6, color);
    let bar_stroke = Stroke::new(2.0, color);

    match icon {
        IslandIcon::Gauge => {
            for (x, height) in [(-5.0, 7.0), (0.0, 12.0), (5.0, 9.0)] {
                painter.line_segment([point(x, 6.0 - height), point(x, 6.0)], bar_stroke);
            }
        }
        IslandIcon::Accounts => {
            for (x, y) in [(-4.0, -4.0), (4.0, -4.0), (-4.0, 4.0), (4.0, 4.0)] {
                let cell = Rect::from_center_size(point(x, y), Vec2::splat(6.0 * scale));
                painter.rect_stroke(cell, 2.0, stroke, StrokeKind::Inside);
            }
        }
        IslandIcon::Sync => {
            let points = vec![
                point(-8.0, 0.0),
                point(-4.0, 0.0),
                point(-2.0, -6.0),
                point(1.0, 7.0),
                point(3.0, 0.0),
                point(8.0, 0.0),
            ];
            painter.add(egui::Shape::line(points, stroke));
        }
        IslandIcon::Settings => {
            let knobs = [-2.0, 3.0, -4.0];
            for (row, knob_x) in [-5.0_f32, 0.0, 5.0].iter().zip(knobs) {
                painter.line_segment([point(-8.0, *row), point(8.0, *row)], stroke);
                painter.circle_filled(point(knob_x, *row), 2.0 * scale, color);
            }
        }
        IslandIcon::Refresh => paint_refresh(painter, center, size, color, 0.0),
        IslandIcon::DockTop
        | IslandIcon::DockLeft
        | IslandIcon::DockRight
        | IslandIcon::DockBottom => {
            let frame = Rect::from_center_size(center, Vec2::new(14.0 * scale, 10.0 * scale));
            painter.rect_stroke(frame, 2.0, stroke, StrokeKind::Inside);
            let inner = frame.shrink(2.0 * scale);
            let thickness = 2.0 * scale;
            let bar = match icon {
                IslandIcon::DockTop => {
                    Rect::from_min_size(inner.min, Vec2::new(inner.width(), thickness))
                }
                IslandIcon::DockBottom => Rect::from_min_size(
                    Pos2::new(inner.left(), inner.bottom() - thickness),
                    Vec2::new(inner.width(), thickness),
                ),
                IslandIcon::DockLeft => {
                    Rect::from_min_size(inner.min, Vec2::new(thickness, inner.height()))
                }
                _ => Rect::from_min_size(
                    Pos2::new(inner.right() - thickness, inner.top()),
                    Vec2::new(thickness, inner.height()),
                ),
            };
            painter.rect_filled(bar, 1.0, color);
        }
        IslandIcon::ChevronUp => {
            let points = vec![point(-5.0, 2.5), point(0.0, -3.0), point(5.0, 2.5)];
            painter.add(egui::Shape::line(points, stroke));
        }
        IslandIcon::ChevronDown => {
            let points = vec![point(-5.0, -2.5), point(0.0, 3.0), point(5.0, -2.5)];
            painter.add(egui::Shape::line(points, stroke));
        }
    }
}

/// 300° 圆弧刷新图标；`angle` 让整个圆弧旋转，用于刷新中的转圈动画。
pub fn paint_refresh(painter: &Painter, center: Pos2, size: f32, color: Color32, angle: f32) {
    let scale = size / 18.0;
    let stroke = Stroke::new(1.6, color);
    let radius = 6.0 * scale;
    let start = -0.9_f32;
    let sweep = 300f32.to_radians();
    let mut points = Vec::with_capacity(26);
    for step in 0..=24 {
        let theta = start + sweep * (step as f32 / 24.0) + angle;
        points.push(center + Vec2::new(theta.cos(), theta.sin()) * radius);
    }
    painter.add(egui::Shape::line(points, stroke));

    // 圆弧起点处的箭头，指示刷新方向。
    let tip_angle = start + angle;
    let tip = center + Vec2::new(tip_angle.cos(), tip_angle.sin()) * radius;
    for wing in [-0.55_f32, 0.55] {
        let theta = tip_angle + wing;
        let end = center + Vec2::new(theta.cos(), theta.sin()) * (radius - 3.0 * scale);
        painter.line_segment([tip, end], stroke);
    }
}

// ---- 控件 --------------------------------------------------------------

pub fn icon_button(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    icon: IslandIcon,
    label: &str,
    selected: bool,
    enabled: bool,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    if enabled {
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    }

    let pressed = enabled && response.is_pointer_button_down_on();
    let hovered = enabled && response.hovered();
    let fill = if pressed {
        Color32::from_rgba_unmultiplied(0, 0, 0, 23)
    } else if selected {
        with_alpha(ACCENT, 36)
    } else if hovered {
        HOVER
    } else {
        Color32::TRANSPARENT
    };
    let radius = (rect.height() * 0.5).min(10.0);
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, radius, fill);
    }
    if response.has_focus() {
        ui.painter().rect(
            rect,
            radius,
            Color32::TRANSPARENT,
            Stroke::new(1.0, ACCENT),
            StrokeKind::Inside,
        );
    }
    let icon_color = if !enabled {
        FAINT
    } else if selected {
        ACCENT
    } else {
        MUTED
    };
    paint_icon(ui.painter(), rect.center(), 16.0, icon, icon_color);

    if enabled {
        let response = response
            .on_hover_text(label)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let keyboard = response.has_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
        return response.clicked() || keyboard;
    }
    false
}

pub fn switch(ui: &mut Ui, rect: Rect, id: Id, on: bool, label: &str) -> bool {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::CheckBox, true, label));

    let height = rect.height().max(16.0);
    let track = Rect::from_min_size(
        Pos2::new(rect.right() - height * 1.7, rect.center().y - height * 0.5),
        Vec2::new(height * 1.7, height),
    );
    let base = if on {
        ACCENT
    } else {
        Color32::from_rgba_unmultiplied(120, 120, 128, 72)
    };
    let fill = if response.hovered() {
        base.gamma_multiply(1.08)
    } else {
        base
    };
    ui.painter().rect_filled(track, height * 0.5, fill);

    let t = ui.ctx().animate_bool_with_time(id.with("knob"), on, 0.12);
    let min_x = track.left() + height * 0.5;
    let max_x = track.right() - height * 0.5;
    let knob = Pos2::new(min_x + (max_x - min_x) * t, track.center().y);
    ui.painter()
        .circle_filled(knob, (height * 0.5 - 2.0).max(1.0), Color32::WHITE);

    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let keyboard = response.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    response.clicked() || keyboard
}

pub fn action_button(ui: &mut Ui, rect: Rect, id: Id, label: &str, primary: bool) -> bool {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));

    let pressed = response.is_pointer_button_down_on();
    let hovered = response.hovered();
    let (fill, text_color, stroke) = if primary {
        let fill = if pressed {
            ACCENT.gamma_multiply(0.92)
        } else if hovered {
            ACCENT.gamma_multiply(1.06)
        } else {
            ACCENT
        };
        (fill, Color32::WHITE, Stroke::NONE)
    } else {
        let alpha = if pressed {
            110
        } else if hovered {
            180
        } else {
            140
        };
        (
            Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
            TEXT,
            Stroke::new(1.0, DIVIDER),
        )
    };

    ui.painter()
        .rect(rect, 9.0, fill, stroke, StrokeKind::Inside);
    if response.has_focus() {
        ui.painter().rect(
            rect.shrink(2.0),
            7.0,
            Color32::TRANSPARENT,
            Stroke::new(1.0, ACCENT),
            StrokeKind::Inside,
        );
    }
    paint_text(
        ui.painter(),
        rect,
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(10.5),
        text_color,
    );

    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    let keyboard = response.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    response.clicked() || keyboard
}

/// 展开进度 `t` 下的面板圆角：顶部略收紧、底部更圆，模拟胶囊向面板形变。
pub fn panel_radius(t: f32) -> CornerRadius {
    let t = t.clamp(0.0, 1.0);
    let top = (23.0 + (20.0 - 23.0) * t).round() as u8;
    let bottom = (23.0 + (28.0 - 23.0) * t).round() as u8;
    CornerRadius {
        nw: top,
        ne: top,
        sw: bottom,
        se: bottom,
    }
}
