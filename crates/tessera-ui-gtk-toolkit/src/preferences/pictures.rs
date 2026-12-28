// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of the preferences window, painted from what `tessera-ui` declares.

use crate::hud::CairoVectorPainter;
use gtk4::cairo;
use tessera_ui::preferences::diagram::DiagramGeometry;
use tessera_ui::preview::diagram_preview_ink;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::paint::paint_mouse_diagram;

mod cache;
mod layout_preview;
pub(crate) use layout_preview::draw_rounded_rect;
#[doc(hidden)]
pub mod picture;

/// Strokes `geometry` on a `width` x `height` surface in the theme of `dark`.
pub(crate) fn draw_diagram(
    cr: &cairo::Context,
    width: f64,
    height: f64,
    drawn: &DrawnValues,
    dark: bool,
    geometry: &DiagramGeometry,
) {
    use tessera_ui::preview::artwork::{Artwork, Diagram, Playback};
    if let Some(diagram) = Diagram::for_geometry(geometry, false)
        && let Some(image) = Artwork::Diagram(diagram)
            .frame(
                dark,
                Some(tessera_ui::preview::preview_palette(drawn, dark)),
                None,
                Playback::Still,
            )
            .and_then(|frame| frame.paint(width.round() as u32, height.round() as u32))
    {
        layout_preview::draw_artwork(cr, &image, width, height);
        return;
    }
    let stroke = diagram_preview_ink(geometry, drawn, width, height, dark);
    let mut painter = CairoVectorPainter::new(cr);
    paint_mouse_diagram(&mut painter, geometry, width, height, stroke);
}
