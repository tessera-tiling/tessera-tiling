// SPDX-License-Identifier: GPL-3.0-or-later
//! Paint choices for renderers that expose only a reduced set of picture primitives.

use tessera_core::layout::LayoutId;

use crate::preferences::diagram::DiagramGeometry;
use crate::preferences::pages::previews::diagram_plan;
use crate::toolkit::component::{Miniature, MiniaturePiece, PreviewFrame};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::factory::Position;
use crate::toolkit::layout::{TranslationTable, Weight};
use crate::toolkit::names::Measure;
use crate::toolkit::paint::{RectF, Rgba, VectorPainter};

use super::{PreviewColor, PreviewPalette, tiles};

/// A picture API with only regular and emphasized glyphs may choose where the two meet.
#[derive(Clone, Copy)]
pub enum PictureWeights {
    SemiboldAndAbove,
    AnyEmphasis,
}

impl PictureWeights {
    pub fn emphasized(self, weight: Weight) -> bool {
        match self {
            Self::SemiboldAndAbove => weight.css() >= Weight::Semibold.css(),
            Self::AnyEmphasis => weight != Weight::Regular,
        }
    }

    pub fn svg_weight(self, weight: Weight) -> u16 {
        if self.emphasized(weight) {
            Weight::Semibold.css()
        } else {
            Weight::Regular.css()
        }
    }
}

pub fn picture_text_size(size: f64) -> f64 {
    size.max(1.0)
}

pub fn preview_palette(drawn: &DrawnValues, dark: bool) -> &PreviewPalette {
    if dark {
        &drawn.dark.preview
    } else {
        &drawn.light.preview
    }
}

pub fn spacing_preview_palette(
    drawn: &DrawnValues,
    dark: bool,
    spacing: bool,
    high_contrast: impl FnOnce() -> bool,
) -> PreviewPalette {
    let mut palette = *preview_palette(drawn, dark);
    if spacing && high_contrast() {
        palette.window.stroke = palette.ink;
    }
    palette
}

/// On a dark row, the selection fill can disappear behind the diagram.
pub fn diagram_preview_ink(
    geometry: &DiagramGeometry,
    drawn: &DrawnValues,
    width: f64,
    height: f64,
    dark: bool,
) -> PreviewColor {
    if dark {
        drawn.dark.preview.ink
    } else {
        diagram_plan(geometry, drawn, width, height, dark).stroke
    }
}

pub fn effective_preview_cap(frame: &PreviewFrame, compact: bool) -> Option<f64> {
    frame
        .cap_width
        .filter(|_| !(compact && frame.spacing.is_some()))
}

pub const fn preview_is_fluid(frame: &PreviewFrame) -> bool {
    frame.cap_width.is_none() && frame.spacing.is_none()
}

pub fn fluid_preview_size(frame: &PreviewFrame, width: f64) -> Option<(f64, f64)> {
    (preview_is_fluid(frame) && width >= 1.0).then(|| (width, (width * frame.aspect).round()))
}

pub fn preview_width_changed(previous: f64, now: f64) -> bool {
    // Native widths are finite. Keep the redraw for an uncomparable measurement as well.
    !matches!(
        (now - previous).abs().partial_cmp(&0.5),
        Some(std::cmp::Ordering::Less)
    )
}

pub fn scaled_title_line(height: f64, scale: f64) -> f64 {
    (height * scale).max(1.0)
}

pub fn window_miniature_size(
    position: Position,
    preview: Option<&PreviewFrame>,
    table: &impl TranslationTable,
) -> (f64, f64) {
    let width = match position {
        Position::Frame(rect) if rect.width > 0 => f64::from(rect.width),
        _ => f64::from(table.metric(Measure::AreaCardMinWidth)),
    };
    let height = preview.map_or(width * 10.0 / 16.0, |frame| width * frame.aspect);
    (width, height)
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum TileDashing {
    Explicit,
    Layout,
}

pub fn layout_tile_dashed(layout: LayoutId) -> bool {
    layout == LayoutId::Floating
}

pub fn miniature_paint_order(
    miniature: &Miniature,
    dashing: TileDashing,
) -> impl Iterator<Item = (&MiniaturePiece, bool)> {
    let tiled_dash = dashing == TileDashing::Layout && layout_tile_dashed(miniature.layout);
    miniature
        .tiled
        .iter()
        .map(move |tile| (tile, tiled_dash))
        .chain(miniature.floating.iter().map(|tile| (tile, true)))
}

pub struct HudMiniatureBadge {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub text_size: f32,
}

pub fn hud_miniature_badge(hidden: usize, width: f32, height: f32) -> Option<HudMiniatureBadge> {
    (hidden > 0).then(|| HudMiniatureBadge {
        text: format!("+{hidden}"),
        x: width - 4.0,
        y: height - 4.0,
        text_size: 10.0,
    })
}

pub fn hud_tile_letter_size(width: f32, height: f32) -> f32 {
    (width.min(height) * 0.5).clamp(8.0, 18.0)
}

/// Render the tray's accent shape without its optional badge.
pub fn paint_menu_tile_layer(painter: &mut impl VectorPainter, plan: &tiles::MenuThumbnailPlan) {
    painter.fill_rounded_rect(
        RectF::from(plan.backdrop.rect),
        plan.backdrop.radius,
        Rgba::from_preview(plan.backdrop_color, plan.backdrop_opacity),
    );
    let accent = Rgba::from_preview(plan.accent, 1.0);
    for tile in &plan.tiles {
        let rect = RectF::from(tile.shape.rect);
        if tile.main {
            painter.fill_rounded_rect(rect, tile.shape.radius, accent);
        } else {
            painter.stroke_rounded_rect(rect, tile.shape.radius, accent, plan.stroke_width, None);
        }
    }
}

/// From the centre of a label down to its baseline, in ems: half the height of a capital, which
/// sans-serif faces share. The line box that a toolkit centres is different in each.
pub const HALF_CAPITAL: f64 = 0.36;

/// Distinct passes keep tiled lettering behind floating windows in a live area card.
pub const AREA_PICTURE_PASSES: [&str; 3] = ["tiledBodies", "tiledLetters", "floating"];
pub const AREA_PICTURE_CANVAS_OPACITY: f64 = 0.06;
pub const AREA_PICTURE_GLYPH_WEIGHT: Weight = Weight::Semibold;

pub const fn area_picture_tone(main: bool) -> &'static str {
    if main { "main" } else { "tiled" }
}

pub struct AreaPictureInk {
    pub tile: PreviewColor,
    pub main: PreviewColor,
    pub tiled_letter: PreviewColor,
    pub main_letter: PreviewColor,
    pub outline_and_floating_letter: PreviewColor,
}

pub const fn area_picture_ink(palette: &PreviewPalette) -> AreaPictureInk {
    AreaPictureInk {
        tile: palette.window.fill,
        main: palette.accent.fill,
        tiled_letter: palette.ink,
        main_letter: palette.accent.dots,
        outline_and_floating_letter: palette.window.stroke,
    }
}

pub fn hud_card_tile_fill(
    main: bool,
    main_fill: crate::toolkit::names::ColorSpec,
    tile_fill: crate::toolkit::names::ColorSpec,
) -> crate::toolkit::names::ColorSpec {
    if main { main_fill } else { tile_fill }
}
