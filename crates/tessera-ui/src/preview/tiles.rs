// SPDX-License-Identifier: GPL-3.0-or-later
//! Tiles of the layout thumbnails the HUD card and the status menu draw.

mod card;
mod menu;

pub use card::{
    HudBadgePlan, HudThumbnailPlan, HudTilePlan, card_thumbnail_plan, hud_thumbnail_plan,
};
pub use menu::{MenuBadgePlan, MenuThumbnailPlan, MenuTilePlan, menu_thumbnail_plan};

use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};

use super::PreviewRect;
use crate::toolkit::component::{Miniature, MiniaturePiece};
use crate::toolkit::drawn::{DrawnValues, PREVIEW_AREA};

/// Windows in the card's thumbnail (thumb(layoutId, 4)`).
pub const HUD_SAMPLE_WINDOWS: u64 = 4;

/// One window of a thumbnail: `(x, y, width, height, main)`, the first four as fractions of the
/// box.
type Frame = (f64, f64, f64, f64, bool);

/// The frames of `windows` windows of `layout`: the layout engine's arrangement at its default
/// options, so the thumbnail, the preview and the spacing picture draw the same frames. A
/// maximized layout is one frame and a floating layout is the sample cascade,
/// which the engine does not place.
fn thumbnail_frames(layout: LayoutId, windows: u64) -> Vec<Frame> {
    let n = usize::try_from(windows.max(1)).unwrap_or(usize::MAX);
    let mut frames = match layout {
        LayoutId::Maximized => vec![(0.0, 0.0, 1.0, 1.0, true)],
        LayoutId::Floating => {
            let thumbnail = DrawnValues::DEFAULT.thumbnail;
            (0..n.min(thumbnail.floating_max))
                .map(|i| {
                    let step = i as f64;
                    (
                        thumbnail.floating_start.0 - step * thumbnail.floating_step.0,
                        thumbnail.floating_start.1 - step * thumbnail.floating_step.1,
                        thumbnail.floating_size.0,
                        thumbnail.floating_size.1,
                        false,
                    )
                })
                .collect()
        }
        _ => engine_frames(layout, windows),
    };
    if layout != LayoutId::Floating
        && !frames.iter().any(|frame| frame.4)
        && let Some(first) = frames.first_mut()
    {
        first.4 = true;
    }
    frames
}

/// Resolution of the arrangement [`engine_frames`] takes: fine enough that the engine's
/// whole-pixel frames carry no visible rounding.
const ENGINE_RESOLUTION: u32 = 10_000;

/// The layout engine's arrangement of `windows` windows, for a layout without a drawing of its
/// own; its first window is the main one.
fn engine_frames(layout: LayoutId, windows: u64) -> Vec<Frame> {
    let Some(area) = Rect::new(0, 0, ENGINE_RESOLUTION, ENGINE_RESOLUTION) else {
        return Vec::new();
    };
    let tiles: Vec<WindowTile> = (1..=windows)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect();
    let Ok(placements) = compute_layout(layout, area, &tiles, &LayoutOptions::default()) else {
        return Vec::new();
    };
    let size = f64::from(ENGINE_RESOLUTION);
    tiles
        .iter()
        .filter_map(|tile| placements.iter().find(|p| p.window == tile.window))
        .enumerate()
        .map(|(index, p)| {
            let f = p.frame;
            (
                f64::from(f.x()) / size,
                f64::from(f.y()) / size,
                f64::from(f.width()) / size,
                f64::from(f.height()) / size,
                index == 0,
            )
        })
        .collect()
}

/// The tiles of the card's thumbnail of `layout`, in the 160 × 100 canvas of
/// [`super`], each with whether it is a main window (frames). Each tile sits
/// 3 % of the canvas in from its edge and 3 % from its neighbours, per axis.
pub fn hud_tiles(layout: LayoutId) -> Vec<(PreviewRect, bool)> {
    hud_tiles_for(layout, HUD_SAMPLE_WINDOWS)
}

/// [`hud_tiles`] for `windows` windows (the status menu draws 3). Windows stacked on one frame show once: [`thumbnail_miniature`] counts the
/// rest as hidden.
pub fn hud_tiles_for(layout: LayoutId, windows: u64) -> Vec<(PreviewRect, bool)> {
    const PAD: f64 = 0.03;
    const GAP: f64 = 0.03;
    let (width, height) = (
        f64::from(PREVIEW_AREA.width()),
        f64::from(PREVIEW_AREA.height()),
    );
    let span = 1.0 - 2.0 * PAD;
    let mut tiles: Vec<(PreviewRect, bool)> = Vec::new();
    for (x, y, w, h, main) in thumbnail_frames(layout, windows) {
        let tile = PreviewRect {
            x: (PAD + x * span + GAP / 2.0) * width,
            y: (PAD + y * span + GAP / 2.0) * height,
            width: (w * span - GAP) * width,
            height: (h * span - GAP) * height,
        };
        if !tiles.iter().any(|(seen, _)| *seen == tile) {
            tiles.push((tile, main));
        }
    }
    tiles
}

/// What the thumbnail of `windows` windows of `layout` draws: the tiled pieces (the floating
/// ones for a floating layout) and the `+N` of the windows a frame covers.
#[must_use]
pub fn thumbnail_miniature(layout: LayoutId, windows: u64) -> Miniature {
    let pieces: Vec<MiniaturePiece> = hud_tiles_for(layout, windows)
        .into_iter()
        .map(|(rect, main)| MiniaturePiece {
            rect,
            letter: String::new(),
            main,
        })
        .collect();
    let hidden = usize::try_from(windows.max(1))
        .unwrap_or(usize::MAX)
        .saturating_sub(pieces.len());
    let (tiled, floating) = if layout == LayoutId::Floating {
        (Vec::new(), pieces)
    } else {
        (pieces, Vec::new())
    };
    Miniature {
        layout,
        tiled,
        floating,
        hidden,
        picture_aspect: None,
    }
}

/// Windows in the status-menu thumbnail; follows the shared preview sample.
pub const MENU_THUMBNAIL_WINDOWS: u64 = DrawnValues::DEFAULT.preview.spacing_windows;

/// The tiles of a status-menu entry's thumbnail of `layout` and how many windows hide behind
/// them (`+N`, `lv-more`): windows stacked on one frame (maximized) show
/// once and the rest count as hidden. `None` when the layout engine refuses the layout.
pub fn menu_tiles_for(layout: LayoutId) -> Option<(Vec<(PreviewRect, bool)>, usize)> {
    let miniature = thumbnail_miniature(layout, MENU_THUMBNAIL_WINDOWS);
    let tiles: Vec<(PreviewRect, bool)> = miniature
        .tiled
        .iter()
        .chain(&miniature.floating)
        .map(|piece| (piece.rect, piece.main))
        .collect();
    (!tiles.is_empty()).then_some((tiles, miniature.hidden))
}

/// `rect` of the preview canvas in an image of `size`, `edge` in from each side.
fn scaled(rect: PreviewRect, size: (f64, f64), edge: f64, drawn: &DrawnValues) -> PreviewRect {
    let area = drawn.preview.area;
    let (width, height) = (f64::from(area.width()), f64::from(area.height()));
    let (span_x, span_y) = (size.0 - 2.0 * edge, size.1 - 2.0 * edge);
    PreviewRect {
        x: edge + rect.x / width * span_x,
        y: edge + rect.y / height * span_y,
        width: rect.width / width * span_x,
        height: rect.height / height * span_y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adaptive_thumbnails_match_the_desktop_card() {
        assert_eq!(
            engine_frames(LayoutId::AdaptiveColumns, 4),
            [
                (0., 0., 0.5, 0.5, true),
                (0., 0.5, 0.5, 0.5, false),
                (0.5, 0., 0.5, 0.5, false),
                (0.5, 0.5, 0.5, 0.5, false)
            ]
        );
    }
}
