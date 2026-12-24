//! The Encore 1920×1080 design stage, scaled uniformly to fit any window (`min(w/1920, h/1080)`) and grown in the
//! longer direction to fill it, with no black bars.
//! Matches `design-system/encore/stage.tsx` 1:1.

use std::cell::Cell;

pub const STAGE_W: f32 = 1920.0;
pub const STAGE_H: f32 = 1080.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageMetrics {
    pub viewport_w: f32,
    pub viewport_h: f32,
    pub scale: f32,
}

impl StageMetrics {
    pub fn fit(viewport_w: f32, viewport_h: f32) -> Self {
        let vw = viewport_w.max(1.0);
        let vh = viewport_h.max(1.0);
        let scale = (vw / STAGE_W).min(vh / STAGE_H);
        Self {
            viewport_w: vw,
            viewport_h: vh,
            scale,
        }
    }

    /// Scales a 1920×1080 design pixel measurement to the current viewport size.
    #[inline]
    pub fn px(self, design_px: f32) -> f32 {
        design_px * self.scale
    }
}

thread_local! {
    static SIZE: Cell<(f32, f32)> = const { Cell::new((STAGE_W, STAGE_H)) };
}

/// Called at the start of every view: the size of the stage in design px in this window.
pub fn set_window(m: StageMetrics) {
    SIZE.set((m.viewport_w / m.scale, m.viewport_h / m.scale));
}

/// The stage's width in design px: 1920, or more in a wide window.
pub fn stage_w() -> f32 {
    SIZE.get().0
}

/// The stage's height in design px: 1080, or more in a tall window.
pub fn stage_h() -> f32 {
    SIZE.get().1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_scales_uniformly_at_1080p_720p_and_ultrawide() {
        let m1080 = StageMetrics::fit(1920.0, 1080.0);
        assert!((m1080.scale - 1.0).abs() < 1e-6);

        let m720 = StageMetrics::fit(1280.0, 720.0);
        assert!((m720.scale - (2.0 / 3.0)).abs() < 1e-5);
        assert!((m720.px(108.0) - 72.0).abs() < 1e-4);

        let ultra = StageMetrics::fit(2560.0, 1080.0);
        assert!((ultra.scale - 1.0).abs() < 1e-6);
        set_window(ultra);
        assert_eq!((stage_w(), stage_h()), (2560.0, 1080.0));
        set_window(StageMetrics::fit(1280.0, 800.0));
        assert_eq!((stage_w().round(), stage_h().round()), (1920.0, 1200.0));
        set_window(m1080);
    }
}
