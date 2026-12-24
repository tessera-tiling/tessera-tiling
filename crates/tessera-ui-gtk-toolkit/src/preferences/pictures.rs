// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of the preferences window, painted from what `tessera-ui` declares.

use crate::hud::CairoVectorPainter;
use gtk4::cairo;
use tessera_ui::preferences::diagram::DiagramGeometry;
use tessera_ui::preferences::pages::previews::diagram_plan;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::paint::paint_mouse_diagram;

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
    // A dark theme's selection fill can disappear against the row behind the drawing.
    let stroke = if dark {
        drawn.dark.preview.ink
    } else {
        diagram_plan(geometry, drawn, width, height, dark).stroke
    };
    let mut painter = CairoVectorPainter::new(cr);
    paint_mouse_diagram(&mut painter, geometry, width, height, stroke);
}
