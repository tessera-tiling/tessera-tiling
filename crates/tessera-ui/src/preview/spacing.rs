// SPDX-License-Identifier: GPL-3.0-or-later
//! The spacing a preview shows: the `thumb(…, { gap, pad })` windows and rectangles.

use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions};

use super::{PreviewRect, arrangement};
use crate::preferences::Margins;
use crate::toolkit::drawn::PREVIEW_AREA;

/// The share of the screen the main pane takes as the fraction the layouts take, from the
/// percent the preferences store: the one place the scale of 100 is written.
#[must_use]
pub fn main_pane_ratio_fraction(percent: u32) -> f64 {
    f64::from(percent) / 100.0
}

/// Largest distance, in pixels, that the spacing preview tells apart: a bigger value would squeeze the windows out of the picture.
pub const SPACING_PREVIEW_MAX_PX: u32 = 40;
/// Percent of the screen a distance of one pixel takes in the spacing preview.
const SPACING_PERCENT_PER_PX: f64 = 0.25;
/// Gap between windows, in percent of the screen, while the margins are off.
const NO_MARGIN_GAP_PERCENT: f64 = 0.4;

/// Percent of the picture a distance of one pixel takes in the picture of a layout:
/// `thumb(…, { gap, pad })` of the prototype takes `px / 5` percent plus one.
const THUMB_PERCENT_PER_PX: f64 = 0.2;
/// Largest distance, in pixels, that the picture of a layout tells apart.
const THUMB_MAX_PX: u32 = 30;
/// Gap between windows, in percent of the picture, while the margins are off.
const THUMB_NO_MARGIN_GAP_PERCENT: f64 = 0.6;

/// The share of the picture, in percent, that a distance of `px` pixels takes in the picture of a
/// layout: one percent plus `px / 5`, capped at [`THUMB_MAX_PX`].
#[must_use]
pub fn thumb_percent(px: u32) -> f64 {
    f64::from(px.min(THUMB_MAX_PX)) * THUMB_PERCENT_PER_PX + 1.0
}

/// The distances the picture of a layout keeps, as the user set them: the gap between two
/// windows and the distance at each screen edge, drawn in the proportions of the
/// `thumb` ([`thumb_percent`]).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LayoutSpacing {
    /// The gap between two windows, in pixels; `None` while the margins are off.
    pub gap: Option<u32>,
    /// The distance at each screen edge, in pixels.
    pub margins: Margins,
}

/// The gap and the four edges of a picture, in the units of its area.
pub(super) struct SceneInsets {
    pub gap: (f64, f64),
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

impl LayoutSpacing {
    pub(super) fn insets(self, width: f64, height: f64) -> SceneInsets {
        let gap = self.gap.map_or(THUMB_NO_MARGIN_GAP_PERCENT, thumb_percent);
        let (across, down) = (width / 100.0, height / 100.0);
        SceneInsets {
            gap: (gap * across, gap * down),
            left: thumb_percent(self.margins.left) * across,
            right: thumb_percent(self.margins.right) * across,
            top: thumb_percent(self.margins.top) * down,
            bottom: thumb_percent(self.margins.bottom) * down,
        }
    }
}

/// The spacing a preview shows, as the `thumb(…, { gap, pad })` draws it: every
/// distance is `px / 4` percent of the screen side it follows (`px` stops at
/// [`SPACING_PREVIEW_MAX_PX`]), and the windows keep their layout shares of what the edges leave.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SpacingStyle {
    /// Distance between two windows, in pixels; `None` while the margins are off.
    pub gap_px: Option<u32>,
    /// Distance from the top screen edge, in pixels.
    pub top: u32,
    /// Distance from the right screen edge, in pixels.
    pub right: u32,
    /// Distance from the bottom screen edge, in pixels.
    pub bottom: u32,
    /// Distance from the left screen edge, in pixels.
    pub left: u32,
    /// Logical units the picture keeps free at the top (a desktop panel strip).
    pub reserved_top: u32,
}

impl SpacingStyle {
    /// The same distance at the four edges.
    pub fn uniform(gap_px: Option<u32>, edge_px: u32) -> Self {
        Self {
            gap_px,
            top: edge_px,
            right: edge_px,
            bottom: edge_px,
            left: edge_px,
            reserved_top: 0,
        }
    }

    /// Where the window that takes the fraction `share` (`x`, `y`, `width`, `height`, each
    /// from 0 to 1) of the screen stands on the 160×100 canvas.
    fn place(self, share: [f64; 4]) -> PreviewRect {
        let percent = |px: u32| f64::from(px.min(SPACING_PREVIEW_MAX_PX)) * SPACING_PERCENT_PER_PX;
        let gap = self.gap_px.map_or(NO_MARGIN_GAP_PERCENT, percent);
        let (left, right) = (percent(self.left), percent(self.right));
        let (top, bottom) = (percent(self.top), percent(self.bottom));
        let (span_x, span_y) = (100.0 - left - right, 100.0 - top - bottom);
        let width = f64::from(PREVIEW_AREA.width());
        let reserved = f64::from(self.reserved_top);
        let height = f64::from(PREVIEW_AREA.height()) - reserved;
        let [x, y, w, h] = share;
        PreviewRect {
            x: width * (left + x * span_x + gap / 2.0) / 100.0,
            y: reserved + height * (top + y * span_y + gap / 2.0) / 100.0,
            width: (width * (w * span_x - gap) / 100.0).max(1.0),
            height: (height * (h * span_y - gap) / 100.0).max(1.0),
        }
    }
}

/// A window of the spacing preview: where it stands and whether it takes the accent colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpacedWindow {
    pub rect: PreviewRect,
    pub accent: bool,
}

/// The finished arrangement of `windows` windows of `layout` spaced as the `thumb`
/// does (`style`), in opening order. Only the main pane of `options` counts: the layout keeps
/// its real shares, the spacing is drawn on top. `None` when the layout engine refuses the
/// request.
pub fn spacing_windows(
    layout: LayoutId,
    windows: u64,
    options: &LayoutOptions,
    style: SpacingStyle,
) -> Option<Vec<SpacedWindow>> {
    let options = LayoutOptions {
        margins: Insets::default(),
        ..*options
    };
    let frames = arrangement(layout, windows, &options)?;
    let area = PREVIEW_AREA;
    let (width, height) = (f64::from(area.width()), f64::from(area.height()));
    let count = frames.len();
    Some(
        frames
            .into_iter()
            .enumerate()
            .map(|(index, frame)| SpacedWindow {
                rect: style.place([
                    f64::from(frame.x() - area.x()) / width,
                    f64::from(frame.y() - area.y()) / height,
                    f64::from(frame.width()) / width,
                    f64::from(frame.height()) / height,
                ]),
                accent: is_accent(layout, &options, index, count),
            })
            .collect(),
    )
}

/// The main pane is what a layout puts first. A maximized stack shows its last window.
pub(super) fn is_accent(
    layout: LayoutId,
    options: &LayoutOptions,
    index: usize,
    count: usize,
) -> bool {
    if layout.is_paned() {
        index < options.main_pane_count
    } else if layout == LayoutId::Maximized {
        index + 1 == count
    } else {
        index == 0
    }
}

/// The indices of the windows of `windows` a thumbnail draws: those no window opened after
/// them covers exactly (a maximized stack puts all of them on one frame, and only the last shows).
/// The rest are the "+N" badge: `windows.len()` minus the length of the result.
pub fn visible_windows(windows: &[SpacedWindow]) -> Vec<usize> {
    (0..windows.len())
        .filter(|&index| {
            !windows[index + 1..]
                .iter()
                .any(|later| later.rect == windows[index].rect)
        })
        .collect()
}

/// Where the three windows of the spacing preview sit on the 160×100 canvas: a
/// large one on the left and two stacked on the right, `padding` from the canvas
/// edges and `gap_px` from each other (`None` while margins are off), as [`SpacingStyle`] spaces them.
pub fn spacing_rects(gap_px: Option<u32>, padding: Margins) -> [PreviewRect; 3] {
    let style = SpacingStyle {
        gap_px,
        top: padding.top,
        right: padding.right,
        bottom: padding.bottom,
        left: padding.left,
        reserved_top: 0,
    };
    [
        [0.0, 0.0, 0.5, 1.0],
        [0.5, 0.0, 0.5, 0.5],
        [0.5, 0.5, 0.5, 0.5],
    ]
    .map(|share| style.place(share))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_and_bsp_emphasize_the_first_window() {
        for layout in [LayoutId::Grid, LayoutId::Bsp] {
            let windows = spacing_windows(
                layout,
                4,
                &LayoutOptions::default(),
                SpacingStyle::uniform(None, 0),
            )
            .expect("layout has windows");
            assert_eq!(
                windows
                    .iter()
                    .map(|window| window.accent)
                    .collect::<Vec<_>>(),
                vec![true, false, false, false]
            );
        }
    }

    #[test]
    fn spacing_rects_scale_the_distances_to_the_screen_and_clamp_them() {
        // A distance of 10 px is 10 / 4 = 2.5 % of the screen side; the gap between windows
        // takes half of it from each neighbour.
        let padding = Margins {
            top: 12,
            right: 20,
            bottom: 24,
            left: 8,
        };
        let [left, top, bottom] = spacing_rects(Some(10), padding);
        let close = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} != {b}");
        close(left.x, 160.0 * 0.0325);
        close(left.y, 100.0 * 0.0425);
        close(top.x - (left.x + left.width), 160.0 * 0.025);
        close(bottom.y - (top.y + top.height), 100.0 * 0.025);
        close(top.x + top.width, 160.0 * (1.0 - 0.05 - 0.0125));
        close(bottom.y + bottom.height, 100.0 * (1.0 - 0.06 - 0.0125));

        // Margins off: a 0.4 % gap, not a touching pair.
        let [off_left, off_top, _] = spacing_rects(None, Margins::default());
        close(off_top.x - (off_left.x + off_left.width), 160.0 * 0.004);
        let large = Margins {
            top: 900,
            right: 900,
            bottom: 900,
            left: 900,
        };
        let capped = Margins {
            top: 40,
            right: 40,
            bottom: 40,
            left: 40,
        };
        assert_eq!(
            spacing_rects(Some(900), large),
            spacing_rects(Some(40), capped)
        );
    }

    #[test]
    fn the_spacing_picture_keeps_the_layout_shares_and_ignores_the_engine_margins() {
        let style = SpacingStyle::uniform(Some(10), 10);
        let options = LayoutOptions {
            margins: Insets {
                top: 9,
                right: 9,
                bottom: 9,
                left: 9,
            },
            ..LayoutOptions::default()
        };
        let spaced = spacing_windows(LayoutId::Tall, 3, &options, style).expect("tall tiles");
        let flat = spacing_windows(LayoutId::Tall, 3, &LayoutOptions::default(), style)
            .expect("tall tiles");
        assert_eq!(spaced, flat);
        assert_eq!(spaced.len(), 3);
        assert_eq!(
            spaced
                .iter()
                .map(|window| window.accent)
                .collect::<Vec<_>>(),
            [true, false, false]
        );
        // The main pane keeps its share of the width: 60 % of the inner span, less the gap.
        let wide_main = LayoutOptions {
            main_pane_ratio: 0.6,
            ..LayoutOptions::default()
        };
        let main =
            spacing_windows(LayoutId::Tall, 3, &wide_main, style).expect("tall tiles")[0].rect;
        assert!((main.width - 160.0 * (0.6 * 95.0 - 2.5) / 100.0).abs() < 0.8);
    }

    #[test]
    fn the_reserved_top_pushes_the_windows_under_the_panel() {
        let style = SpacingStyle {
            reserved_top: 3,
            ..SpacingStyle::uniform(None, 0)
        };
        let spaced = spacing_windows(LayoutId::Maximized, 1, &LayoutOptions::default(), style)
            .expect("maximized tiles");
        assert!(spaced[0].rect.y >= 3.0);
    }
}
