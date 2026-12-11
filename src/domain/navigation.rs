//! Page index math, zoom levels and scroll position. Pure functions only.

use serde::{Deserialize, Serialize};

/// Zoom state of the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ZoomMode {
    /// Absolute scale factor; clamped to [`ZoomMode::MIN_SCALE`]..=`[`MAX_SCALE`].
    Percent(f32),
    /// Scale so page width fills the viewport width.
    FitWidth,
    /// Scale so the whole page fits the viewport (both axes).
    FitPage,
}

impl Default for ZoomMode {
    fn default() -> Self {
        Self::FitWidth
    }
}

impl ZoomMode {
    pub const MIN_SCALE: f32 = 0.25;
    pub const MAX_SCALE: f32 = 8.0;

    /// Resolve to a concrete scale factor given viewport and page geometry
    /// (all in points or pixels — the ratio is what matters).
    ///
    /// `viewport_w/h` may be zero (e.g. before first layout); in that case
    /// fit modes fall back to 1.0 instead of dividing by zero.
    pub fn resolve_scale(
        &self,
        viewport_w: f32,
        viewport_h: f32,
        page_w: f32,
        page_h: f32,
    ) -> f32 {
        let scale = match self {
            ZoomMode::Percent(s) => *s,
            ZoomMode::FitWidth | ZoomMode::FitPage => {
                if viewport_w <= 0.0 || viewport_h <= 0.0 || page_w <= 0.0 || page_h <= 0.0 {
                    return 1.0;
                }
                let by_width = viewport_w / page_w;
                match self {
                    ZoomMode::FitWidth => by_width,
                    _ => by_width.min(viewport_h / page_h),
                }
            }
        };
        scale.clamp(Self::MIN_SCALE, Self::MAX_SCALE)
    }

    /// Step the percent zoom in/out multiplicatively (one UI "step").
    pub fn step_percent(&self, direction: i32) -> ZoomMode {
        let current = match self {
            ZoomMode::Percent(s) => *s,
            // Stepping from a fit mode anchors at 100%.
            _ => 1.0,
        };
        const FACTOR: f32 = 1.25; // 25% per step
        let next = if direction > 0 {
            current * FACTOR
        } else {
            current / FACTOR
        };
        ZoomMode::Percent(next.clamp(Self::MIN_SCALE, Self::MAX_SCALE))
    }
}

/// Keep a 0-based page index inside `[0, page_count)`.
///
/// An empty document (page_count == 0) always yields 0; callers must treat
/// that as "no pages" rather than indexing.
pub fn clamp_page_index(page: usize, page_count: usize) -> usize {
    if page_count == 0 {
        0
    } else {
        page.min(page_count - 1)
    }
}

/// Vertical scroll offset (in pixels) for continuous mode, given the current
/// page and per-page heights. Returns the offset of the top of `page`.
pub fn scroll_offset_for_page(page: usize, page_heights: &[f32], gap: f32) -> f32 {
    let mut offset = 0.0;
    for (i, h) in page_heights.iter().enumerate().take(page.min(page_heights.len())) {
        offset += h + gap;
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_page_index_stays_in_range() {
        assert_eq!(clamp_page_index(0, 10), 0);
        assert_eq!(clamp_page_index(9, 10), 9);
        assert_eq!(clamp_page_index(42, 10), 9);
        assert_eq!(clamp_page_index(5, 0), 0); // empty doc
    }

    #[test]
    fn percent_zoom_is_clamped() {
        let z = ZoomMode::Percent(0.01);
        assert!((z.resolve_scale(800.0, 600.0, 612.0, 792.0) - 0.25).abs() < 1e-6);
        let z = ZoomMode::Percent(100.0);
        assert!((z.resolve_scale(800.0, 600.0, 612.0, 792.0) - 8.0).abs() < 1e-6);
    }

    #[test]
    fn fit_width_uses_width_ratio() {
        let z = ZoomMode::FitWidth;
        // viewport 612 wide, page 306 wide -> scale 2.0
        assert!((z.resolve_scale(612.0, 792.0, 306.0, 396.0) - 2.0).abs() < 1e-6);
    }

    #[test]
    fn fit_page_respects_both_axes() {
        let z = ZoomMode::FitPage;
        // wide viewport, tall page: height binds
        let s = z.resolve_scale(2000.0, 400.0, 100.0, 800.0);
        assert!((s - 0.5).abs() < 1e-6); // 400/800 = 0.5 < 2000/100
    }

    #[test]
    fn fit_modes_survive_zero_geometry() {
        assert_eq!(ZoomMode::FitWidth.resolve_scale(0.0, 0.0, 0.0, 0.0), 1.0);
    }

    #[test]
    fn step_percent_round_trips() {
        let z = ZoomMode::Percent(1.0);
        let up = z.step_percent(1);
        let back = up.step_percent(-1);
        match (z, back) {
            (ZoomMode::Percent(a), ZoomMode::Percent(b)) => {
                assert!((a - b).abs() < 1e-6);
            }
            _ => panic!("expected percent modes"),
        }
    }

    #[test]
    fn scroll_offset_sums_previous_pages() {
        let heights = vec![100.0, 200.0, 50.0];
        assert_eq!(scroll_offset_for_page(0, &heights, 8.0), 0.0);
        assert_eq!(scroll_offset_for_page(1, &heights, 8.0), 108.0);
        assert_eq!(scroll_offset_for_page(2, &heights, 8.0), 316.0);
        // out-of-range page clamps to last known offset
        assert_eq!(scroll_offset_for_page(99, &heights, 8.0), 374.0);
    }
}