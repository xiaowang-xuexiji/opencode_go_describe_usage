//! 灵动岛几何：全部为 egui 逻辑点坐标的纯函数，便于单测。

use eframe::egui::{Pos2, Rect, Vec2};

use crate::config::IslandAnchor;

/// 面板四周留给投影的透明边距。
pub const SHADOW_MARGIN: f32 = 18.0;
/// 窗口与所在显示器工作区边缘的间距。
pub const EDGE_GAP: f32 = 8.0;
/// 收起胶囊的高度。
pub const PILL_HEIGHT: f32 = 46.0;
/// 收起胶囊的最小宽度；未展开时左侧状态与账户计数需要这个下限。
pub const PILL_MIN_W: f32 = 268.0;
/// 收起胶囊的最大宽度；超过 5 个环后不再加宽。
pub const PILL_MAX_W: f32 = 344.0;
/// 左右停靠时收起胶囊的固定宽度。
pub const PILL_SIDE_W: f32 = 124.0;
/// 上下停靠时每个环形进度条的横向占位。
pub const RING_SLOT: f32 = 36.0;
/// 左右停靠时每个环形进度条的纵向占位。
pub const RING_ROW: f32 = 34.0;
/// 横向展开面板高度。
pub const EXPANDED_HEIGHT: f32 = 352.0;
/// 展开面板的最大宽度；四条边共用，整体保持窄面板观感。
pub const PANEL_MAX_W: f32 = 700.0;
/// 低于该宽度时横向布局退化为纵向。
pub const COMPACT_BREAKPOINT: f32 = 520.0;

/// 展开面板的内容排布方向。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LayoutMode {
    Horizontal,
    Vertical,
}

/// 收起胶囊尺寸：环数 ≤ 5。Top/Bottom 横排加宽，Left/Right 竖排加高。
///
/// 计数文字删除后胶囊只放圆点、环与时钟，因此横向起点从 96 算起。
pub fn collapsed_size(anchor: IslandAnchor, rings: usize) -> Vec2 {
    let n = rings.min(5) as f32;
    match anchor {
        IslandAnchor::Top | IslandAnchor::Bottom => Vec2::new(
            (96.0 + n * RING_SLOT).clamp(PILL_MIN_W, PILL_MAX_W),
            PILL_HEIGHT,
        ),
        IslandAnchor::Left | IslandAnchor::Right => Vec2::new(
            PILL_SIDE_W,
            PILL_HEIGHT + if n > 0.0 { n * RING_ROW + 10.0 } else { 0.0 },
        ),
    }
}

/// 目标展开尺寸：只由工作区大小推导，与停靠边无关，并夹到工作区与最小尺寸之间。
///
/// 宽度整体收窄：宽工作区取工作区宽度的 42%（520–700），窄工作区取 80%（320–500）并加高，
/// 四条边共用同一套尺寸（左/右 = 顶/底），停靠只改变面板位置。
/// 工作区过小时仍保证不小于收起胶囊，宁可溢出也不产生不可用的面板。
pub fn expanded_panel_size(work: Vec2) -> Vec2 {
    let mut size = if work.x >= 880.0 {
        Vec2::new((work.x * 0.42).clamp(520.0, PANEL_MAX_W), EXPANDED_HEIGHT)
    } else {
        Vec2::new(
            (work.x * 0.80).clamp(320.0, 500.0),
            (work.y * 0.64).clamp(380.0, 540.0),
        )
    };

    let limit = (work - Vec2::splat(2.0 * (SHADOW_MARGIN + EDGE_GAP)))
        .max(Vec2::new(PILL_MIN_W, PILL_HEIGHT));
    size.x = size.x.min(limit.x).max(PILL_MIN_W);
    size.y = size.y.min(limit.y).max(PILL_HEIGHT);
    size
}

/// 面板尺寸加上四周透明投影边距后的窗口内尺寸。
pub fn window_size(panel: Vec2) -> Vec2 {
    panel + Vec2::splat(2.0 * SHADOW_MARGIN)
}

/// 窄面板使用纵向布局；四条边共用同一判定，与停靠位置无关。
pub fn layout_mode(panel: Vec2) -> LayoutMode {
    if panel.x < COMPACT_BREAKPOINT {
        LayoutMode::Vertical
    } else {
        LayoutMode::Horizontal
    }
}

/// 在窗口内按锚点摆放面板；动画中间帧可能溢出，与窗口矩形相交兜底。
pub fn panel_rect(anchor: IslandAnchor, window: Vec2, panel: Vec2) -> Rect {
    let bounds = Rect::from_min_size(Pos2::ZERO, window);
    let rect = match anchor {
        IslandAnchor::Top => {
            Rect::from_min_size(Pos2::new((window.x - panel.x) * 0.5, SHADOW_MARGIN), panel)
        }
        IslandAnchor::Bottom => Rect::from_min_size(
            Pos2::new(
                (window.x - panel.x) * 0.5,
                window.y - SHADOW_MARGIN - panel.y,
            ),
            panel,
        ),
        IslandAnchor::Left => {
            Rect::from_min_size(Pos2::new(SHADOW_MARGIN, (window.y - panel.y) * 0.5), panel)
        }
        IslandAnchor::Right => Rect::from_min_size(
            Pos2::new(
                window.x - SHADOW_MARGIN - panel.x,
                (window.y - panel.y) * 0.5,
            ),
            panel,
        ),
    };
    rect.intersect(bounds)
}

/// 整窗在显示器工作区中的左上角坐标，四周留 `EDGE_GAP`。
pub fn window_position(anchor: IslandAnchor, work: Rect, window: Vec2) -> Pos2 {
    let (x, y) = match anchor {
        IslandAnchor::Top => (work.center().x - window.x * 0.5, work.top() + EDGE_GAP),
        IslandAnchor::Bottom => (
            work.center().x - window.x * 0.5,
            work.bottom() - EDGE_GAP - window.y,
        ),
        IslandAnchor::Left => (work.left() + EDGE_GAP, work.center().y - window.y * 0.5),
        IslandAnchor::Right => (
            work.right() - EDGE_GAP - window.x,
            work.center().y - window.y * 0.5,
        ),
    };
    Pos2::new(
        clamp_axis(
            x,
            work.left() + EDGE_GAP,
            work.right() - EDGE_GAP - window.x,
        ),
        clamp_axis(
            y,
            work.top() + EDGE_GAP,
            work.bottom() - EDGE_GAP - window.y,
        ),
    )
}

/// 上下界倒置（工作区比窗口还小）时退回下界，避免 `clamp` panic。
fn clamp_axis(value: f32, lo: f32, hi: f32) -> f32 {
    if hi >= lo {
        value.clamp(lo, hi)
    } else {
        lo
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORKS: [Vec2; 3] = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1920.0, 1080.0),
        Vec2::new(760.0, 600.0),
    ];

    fn work_rect(origin: Pos2, size: Vec2) -> Rect {
        Rect::from_min_size(origin, size)
    }

    #[test]
    fn expanded_window_fits_work_area() {
        for work in WORKS {
            let window = window_size(expanded_panel_size(work));
            assert!(
                window.x <= work.x - 16.0 + 0.01,
                "在 {work:?} 下宽度溢出：{window:?}"
            );
            assert!(
                window.y <= work.y - 16.0 + 0.01,
                "在 {work:?} 下高度溢出：{window:?}"
            );
        }
    }

    #[test]
    fn expanded_panel_keeps_minimum_on_tiny_work_area() {
        let work = Vec2::new(200.0, 200.0);
        let panel = expanded_panel_size(work);
        assert!(panel.x >= PILL_MIN_W - 0.01);
        assert!(panel.y >= PILL_HEIGHT - 0.01);
        // 高度方向仍受工作区约束，宽度方向允许因最小宽度溢出。
        assert!(window_size(panel).y <= work.y - 16.0 + 0.01);
    }

    #[test]
    fn side_panel_size_matches_top() {
        // 停靠边不参与尺寸计算，左右与上下共用同一公式，因此左/右/上完全等宽等高。
        let expected = [
            (Vec2::new(1280.0, 720.0), Vec2::new(537.6, EXPANDED_HEIGHT)),
            (
                Vec2::new(1920.0, 1080.0),
                Vec2::new(PANEL_MAX_W, EXPANDED_HEIGHT),
            ),
            (Vec2::new(760.0, 600.0), Vec2::new(500.0, 384.0)),
        ];
        for (work, size) in expected {
            let panel = expanded_panel_size(work);
            assert!(
                (panel.x - size.x).abs() < 0.01 && (panel.y - size.y).abs() < 0.01,
                "{work:?} 应取顶边尺寸，实际 {panel:?}，期望 {size:?}"
            );
        }
    }

    #[test]
    fn collapsed_size_grows_with_rings() {
        for anchor in IslandAnchor::ALL {
            let base = collapsed_size(anchor, 0);
            let full = collapsed_size(anchor, 5);
            let capped = collapsed_size(anchor, 6);
            assert_eq!(capped, full, "{anchor:?} 超过 5 个环后尺寸不应继续增长");

            if anchor.is_side() {
                assert_eq!(base.x, PILL_SIDE_W);
                assert_eq!(full.x, PILL_SIDE_W);
                assert_eq!(base.y, PILL_HEIGHT, "{anchor:?} 0 环仍为胶囊高度");
                assert_eq!(
                    full.y,
                    PILL_HEIGHT + 5.0 * RING_ROW + 10.0,
                    "{anchor:?} 5 环的竖向高度"
                );
                assert!(full.y > collapsed_size(anchor, 1).y);
                assert!(collapsed_size(anchor, 1).y > base.y);
            } else {
                assert_eq!(base.y, PILL_HEIGHT);
                assert_eq!(full.y, PILL_HEIGHT);
                // 96 的起点被最小宽度 268 吞掉，5 环为 96 + 180 = 276。
                assert_eq!(base.x, 268.0, "{anchor:?} 0 环宽度取最小宽度");
                assert_eq!(full.x, 276.0, "{anchor:?} 5 环宽度");
                assert!(full.x > base.x, "{anchor:?} 5 个环应比 0 个环更宽");
                // 宽度随环数单调不减（最小宽度下限会吞掉最初的增量）。
                let mut previous = 0.0;
                for rings in 0..=5 {
                    let width = collapsed_size(anchor, rings).x;
                    assert!(width >= previous - 0.01);
                    previous = width;
                }
            }
        }
    }

    #[test]
    fn panel_rect_aligns_to_anchor() {
        let work = Vec2::new(1280.0, 720.0);
        let panel = expanded_panel_size(work);
        let window = window_size(panel);
        let rect = panel_rect(IslandAnchor::Top, window, panel);
        assert!((rect.left() - (window.x - rect.right())).abs() < 0.01);
        assert!((rect.top() - SHADOW_MARGIN).abs() < 0.01);

        let rect = panel_rect(IslandAnchor::Left, window, panel);
        assert!((rect.left() - SHADOW_MARGIN).abs() < 0.01);
        assert!((rect.top() - (window.y - rect.bottom())).abs() < 0.01);
    }

    #[test]
    fn layout_mode_is_width_driven() {
        let narrow = Vec2::new(760.0, 600.0);
        for anchor in IslandAnchor::ALL {
            let panel = expanded_panel_size(narrow);
            assert_eq!(
                layout_mode(panel),
                LayoutMode::Vertical,
                "{anchor:?} 在窄工作区 {narrow:?} 下应为纵向"
            );
        }
        let wide = Vec2::new(1920.0, 1080.0);
        for anchor in IslandAnchor::ALL {
            let panel = expanded_panel_size(wide);
            assert_eq!(
                layout_mode(panel),
                LayoutMode::Horizontal,
                "{anchor:?} 在宽工作区 {wide:?} 下应为横向"
            );
        }
        // 断点严格小于：恰在断点仍为横向，略窄一格才转纵向。
        assert_eq!(
            layout_mode(Vec2::new(COMPACT_BREAKPOINT, EXPANDED_HEIGHT)),
            LayoutMode::Horizontal
        );
        assert_eq!(
            layout_mode(Vec2::new(COMPACT_BREAKPOINT - 0.5, EXPANDED_HEIGHT)),
            LayoutMode::Vertical
        );
    }

    #[test]
    fn window_position_stays_inside_work_area() {
        let size = Vec2::new(1280.0, 720.0);
        let window = window_size(expanded_panel_size(size));
        for origin in [Pos2::ZERO, Pos2::new(-1920.0, 0.0)] {
            let work = work_rect(origin, size);
            for anchor in IslandAnchor::ALL {
                let pos = window_position(anchor, work, window);
                assert!(pos.x >= work.left() + EDGE_GAP - 0.01);
                assert!(pos.x + window.x <= work.right() - EDGE_GAP + 0.01);
                assert!(pos.y >= work.top() + EDGE_GAP - 0.01);
                assert!(pos.y + window.y <= work.bottom() - EDGE_GAP + 0.01);
            }
        }
    }
}
