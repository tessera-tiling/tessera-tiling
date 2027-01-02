// SPDX-License-Identifier: GPL-3.0-or-later
//! Cairo presentation of neutral picture pixels.

#[cfg(test)]
use super::draw_artwork;
#[cfg(test)]
use crate::hud::CairoVectorPainter;
use gtk4::cairo;
#[cfg(test)]
use tessera_ui::EnvironmentAppearance;
#[cfg(test)]
use tessera_ui::preferences::pages::previews::picture_plan;
#[cfg(test)]
use tessera_ui::preview::artwork::Playback;
#[cfg(test)]
use tessera_ui::preview::{PicturePlan, PreviewPalette};
#[cfg(test)]
use tessera_ui::preview::{ThumbnailCell, preview_palette, thumbnail_plan};
#[cfg(test)]
use tessera_ui::toolkit::component::PreviewFrame;
#[cfg(test)]
use tessera_ui::toolkit::drawn::DrawnValues;
#[cfg(test)]
use tessera_ui::toolkit::paint::paint_layout_preview;

/// Helper function to draw a rounded rectangle in Cairo.
#[cfg(test)]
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

#[cfg(test)]
use tessera_ui::preview::preview_palette as palette_for_scheme;

#[cfg(test)]
pub(super) struct ThumbnailPaint<'a> {
    pub(super) width: f64,
    pub(super) height: f64,
    pub(super) drawn: &'a DrawnValues,
    pub(super) dark: bool,
    pub(super) cells: &'a [ThumbnailCell],
    pub(super) hidden: usize,
    pub(super) picture_aspect: Option<f64>,
}

#[cfg(test)]
pub(super) struct PreviewPaint<'a> {
    pub(super) size: (f64, f64),
    pub(super) drawn: &'a DrawnValues,
    pub(super) dark: bool,
    pub(super) frame: &'a PreviewFrame,
    pub(super) time_ms: u32,
}

#[cfg(test)]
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
        let image = plan
            .artwork(preview_palette(paint.drawn, paint.dark))
            .paint(paint.width.round() as u32, paint.height.round() as u32);
        if let Some(image) = image {
            draw_artwork(cr, &image, paint.width, paint.height);
        }
    }
}

/// Paints a declared preview through the neutral renderer.
#[cfg(test)]
pub(super) fn draw_preview(cr: &cairo::Context, paint: PreviewPaint<'_>) {
    let (width, height) = paint.size;
    let playback = if paint.frame.cap_width.is_some() {
        Playback::Still
    } else {
        Playback::At(paint.time_ms)
    };
    let contrast = crate::preferences::GtkEnvironmentAppearance.prefers_high_contrast();
    if let Some(frame) = paint
        .frame
        .artwork(paint.drawn, paint.dark, contrast, width, height, playback)
        .and_then(|frame| frame.paint(width.round() as u32, height.round() as u32))
    {
        draw_artwork(cr, &frame, width, height);
    }
}

#[cfg(test)]
mod tests;
