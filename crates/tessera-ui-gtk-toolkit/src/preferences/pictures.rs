// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of the preferences window, painted from what `tessera-ui` declares.

#[cfg(test)]
use crate::hud::CairoVectorPainter;
#[cfg(test)]
use gtk4::cairo;
#[cfg(test)]
use tessera_ui::preferences::diagram::DiagramGeometry;
#[cfg(test)]
use tessera_ui::preview::diagram_preview_ink;
#[cfg(test)]
use tessera_ui::toolkit::drawn::DrawnValues;
#[cfg(test)]
use tessera_ui::toolkit::paint::paint_mouse_diagram;

mod cache;
mod layout_preview;
#[cfg(test)]
pub(crate) use layout_preview::draw_rounded_rect;
pub(crate) use layout_preview::{artwork_surface, draw_artwork, draw_artwork_surface};
#[doc(hidden)]
pub mod picture;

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
