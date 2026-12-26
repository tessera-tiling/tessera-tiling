// SPDX-License-Identifier: GPL-3.0-or-later
//! The painters of the pictures of the preferences window: the screen with its windows, the
//! thumbnail of a card and the picture of the spacing. They turn the plan `tessera-ui` hands
//! back ([`PicturePlan`]) into Cairo strokes via [`CairoVectorPainter`] and the neutral
//! `paint_*` functions in `tessera_ui::toolkit::paint`.

use crate::hud::CairoVectorPainter;
use crate::preferences::style::GtkThemePalette;
use gtk4::cairo;
use tessera_ui::preferences::pages::previews::picture_plan;
#[cfg(test)]
use tessera_ui::preview::PicturePlan;
use tessera_ui::preview::{CellKind, PreviewPalette, ThumbnailCell, thumbnail_plan};
use tessera_ui::toolkit::component::PreviewFrame;
use tessera_ui::toolkit::drawn::DrawnValues;
#[cfg(test)]
use tessera_ui::toolkit::paint::paint_layout_preview;
use tessera_ui::toolkit::paint::{paint_area_miniature, paint_spacing_preview};
use tessera_ui::{ColorScheme, EnvironmentAppearance};

/// Helper function to draw a rounded rectangle in Cairo.
pub(crate) fn draw_rounded_rect(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let r = r.clamp(0.0, (w / 2.0).min(h / 2.0));
    let degrees = std::f64::consts::PI / 180.0;

    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -90.0 * degrees, 0.0 * degrees);
    cr.arc(x + w - r, y + h - r, r, 0.0 * degrees, 90.0 * degrees);
    cr.arc(x + r, y + h - r, r, 90.0 * degrees, 180.0 * degrees);
    cr.arc(x + r, y + r, r, 180.0 * degrees, 270.0 * degrees);
    cr.close_path();
}

/// Paints `plan`: it puts the scene where the plan says, then draws the canvas, the windows,
/// and the badge in that order via [`paint_layout_preview`].
#[cfg(test)]
pub(super) fn draw_plan(
    cr: &cairo::Context,
    _drawn: &DrawnValues,
    palette: &PreviewPalette,
    plan: &PicturePlan,
    _font_family: &str,
) {
    let mut painter = CairoVectorPainter::new(cr);
    paint_layout_preview(&mut painter, plan, palette);
}

/// Picks palette for the scheme resolved by the GTK look.
pub(super) fn palette_for_scheme(drawn: &DrawnValues, dark: bool) -> &PreviewPalette {
    if dark {
        &drawn.dark.preview
    } else {
        &drawn.light.preview
    }
}

pub(super) struct ThumbnailPaint<'a> {
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) drawn: &'a DrawnValues,
    pub(super) dark: bool,
    pub(super) cells: &'a [ThumbnailCell],
    pub(super) hidden: usize,
    pub(super) picture_aspect: Option<f64>,
}

pub(super) struct PreviewPaint<'a> {
    pub(super) size: (f64, f64),
    pub(super) drawn: &'a DrawnValues,
    pub(super) dark: bool,
    pub(super) frame: &'a PreviewFrame,
    pub(super) time_ms: u32,
}

pub(super) fn miniature_cells(
    miniature: &tessera_ui::toolkit::component::Miniature,
) -> Vec<ThumbnailCell> {
    let cell = |piece: &tessera_ui::toolkit::component::MiniaturePiece, kind| ThumbnailCell {
        rect: piece.rect,
        letter: piece.letter.clone(),
        kind,
    };
    let tiled = miniature.tiled.iter().map(|piece| {
        cell(
            piece,
            if piece.main {
                CellKind::Main
            } else {
                CellKind::Tiled
            },
        )
    });
    let floating = miniature
        .floating
        .iter()
        .map(|piece| cell(piece, CellKind::Floating));
    tiled.chain(floating).collect()
}

/// Paints the thumbnail cells on a surface, with the badge for hidden windows.
pub(super) fn draw_thumbnail(cr: &cairo::Context, paint: ThumbnailPaint<'_>) {
    if let Some(plan) = thumbnail_plan(
        paint.cells,
        paint.hidden,
        paint.drawn,
        paint.width,
        paint.height,
        paint.picture_aspect,
    ) {
        let mut painter = CairoVectorPainter::new(cr);
        paint_area_miniature(
            &mut painter,
            &plan,
            palette_for_scheme(paint.drawn, paint.dark),
        );
    }
}

/// Paints the declared frame on a surface at `time_ms` of its scene.
pub(super) fn draw_preview(cr: &cairo::Context, paint: PreviewPaint<'_>) {
    let (width, height) = paint.size;
    let mut palette = *palette_for_scheme(paint.drawn, paint.dark);
    if paint.frame.spacing.is_some()
        && crate::preferences::GtkEnvironmentAppearance.prefers_high_contrast()
    {
        palette.window.stroke = palette.ink;
    }
    let scheme = if paint.dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    if let Some(plan) = picture_plan(paint.frame, paint.drawn, width, height, paint.time_ms) {
        let mut painter = CairoVectorPainter::new(cr);
        paint_spacing_preview(&mut painter, &plan, &palette, &GtkThemePalette, scheme);
    }
}

#[cfg(test)]
mod tests;
