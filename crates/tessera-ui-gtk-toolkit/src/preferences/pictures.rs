// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of the preferences window, painted from what `tessera-ui` declares.

#[cfg(test)]
use crate::hud::CairoVectorPainter;
use gtk4::cairo;
#[cfg(test)]
use tessera_ui::preferences::diagram::DiagramGeometry;
use tessera_ui::preview::artwork::PaintedFrame;
#[cfg(test)]
use tessera_ui::preview::diagram_preview_ink;
#[cfg(test)]
use tessera_ui::toolkit::drawn::DrawnValues;
#[cfg(test)]
use tessera_ui::toolkit::paint::paint_mouse_diagram;

mod cache;
#[cfg(test)]
mod layout_preview;
#[cfg(test)]
pub(crate) use layout_preview::draw_rounded_rect;
#[cfg(test)]
mod occlusion;
#[doc(hidden)]
pub mod picture;
pub(crate) fn draw_artwork(cr: &cairo::Context, frame: &PaintedFrame, width: f64, height: f64) {
    if let Some(surface) = artwork_surface(
        frame.pixels.width,
        frame.pixels.height,
        frame.pixels.rgba.clone(),
    ) {
        draw_artwork_surface(cr, &surface, width, height);
    }
}

pub(crate) fn artwork_surface(
    w: usize,
    h: usize,
    mut bytes: Vec<u8>,
) -> Option<cairo::ImageSurface> {
    for pixel in bytes.as_chunks_mut::<4>().0 {
        let [r, g, b, a] = [pixel[0], pixel[1], pixel[2], pixel[3]];
        let component = |v: u8| (u32::from(v) * u32::from(a) + 127) / 255;
        let argb = (u32::from(a) << 24) | (component(r) << 16) | (component(g) << 8) | component(b);
        pixel.copy_from_slice(&argb.to_ne_bytes());
    }
    cairo::ImageSurface::create_for_data(
        bytes,
        cairo::Format::ARgb32,
        i32::try_from(w).ok()?,
        i32::try_from(h).ok()?,
        i32::try_from(w.checked_mul(4)?).ok()?,
    )
    .ok()
}

pub(crate) fn draw_artwork_surface(
    cr: &cairo::Context,
    surface: &cairo::ImageSurface,
    width: f64,
    height: f64,
) {
    let _ = cr.save();
    cr.scale(
        width / f64::from(surface.width()),
        height / f64::from(surface.height()),
    );
    if cr.set_source_surface(surface, 0., 0.).is_ok() {
        let _ = cr.paint();
    }
    let _ = cr.restore();
}

#[cfg(test)]
/// Strokes `geometry` on a `width` x `height` surface in the theme of `dark`.
pub(crate) fn draw_diagram(
    cr: &cairo::Context,
    width: f64,
    height: f64,
    drawn: &DrawnValues,
    dark: bool,
    geometry: &DiagramGeometry,
) {
    let stroke = diagram_preview_ink(geometry, drawn, width, height, dark);
    let mut painter = CairoVectorPainter::new(cr);
    paint_mouse_diagram(&mut painter, geometry, width, height, stroke);
}
