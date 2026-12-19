// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure, toolkit-free preview scene model for tiling layouts.
//!
//! A preview shows what a layout does: windows arrive one at a time and the
//! windows already open move to make room. Every step comes from
//! `tessera-core` layout frames, so the documentation SVGs and the native
//! widget draw the same geometry on the same timeline.

mod build;
mod cells;
mod easing;
mod palette;
mod picture;
mod plan;
mod scene;
mod screen;
mod spacing;
mod spacing_svg;
pub mod svg;
pub mod tiles;

use crate::toolkit::component::PreviewFrame;

pub(crate) use build::{arrangement, build_scene_in};
pub use build::{arrangement_frames, build_scene, build_scene_with};
pub use cells::{
    CellKind, ThumbnailCell, miniature_cells, thumbnail_cells, thumbnail_cells_with,
    thumbnail_hidden, thumbnail_hidden_with, thumbnail_plan,
};
pub(crate) use easing::EASING;
pub use easing::{SWAP_MS, ease, scene_poses, swap_pose, swapping, window_pose};
pub use palette::{PreviewColor, PreviewPalette, PreviewRect, WindowColors};
pub(crate) use palette::{TILE_GAP_FLOOR_PX, WINDOW_GAP, WINDOW_RADIUS, WINDOW_STROKE};
pub use picture::{extent, scene_plan, scene_plan_settled, spacing_plan};
pub use plan::{
    Badge, Canvas, CellPlan, PaletteRole, PictureClock, PictureFit, PicturePlan, RoundRect,
    ScreenGradient, ScreenPlan, Strip, TitleLine, WindowPlan,
};
pub use scene::{PreviewScene, PreviewWindow, WindowPose};
pub use screen::{screen_frame_height, screen_picture};

/// Palette choice for a fixed-scheme preview.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreviewColorScheme {
    Light,
    Dark,
}
pub use spacing::{
    LayoutSpacing, SpacedWindow, SpacingStyle, main_pane_ratio_fraction, spacing_rects,
    spacing_windows, thumb_percent, visible_windows,
};
pub use spacing_svg::{
    render_spacing_svg, render_spacing_svg_with, render_spacing_windows_svg,
    render_spacing_windows_svg_with,
};
pub use svg::{render_svg, render_svg_with};

/// Sample windows in a scene unless the page asks for another count.
pub const SAMPLE_WINDOWS: u64 = 4;

/// Whether the picture `frame` draws stands still: a picture capped to its width (a thumbnail
/// beside a name, the picture a card holds) keeps every window in place; only a sample picture
/// plays its loop. The one rule, declared here: a provider reads it instead of deriving it from
/// the frame's fields.
#[must_use]
pub fn stands_still(frame: &PreviewFrame) -> bool {
    frame.cap_width.is_some()
}
