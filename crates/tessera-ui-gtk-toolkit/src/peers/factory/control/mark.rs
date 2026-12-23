// SPDX-License-Identifier: GPL-3.0-or-later
//! The marks a control carries: the drag grip, the application icon of a row and the default button of a window.

use super::*;

impl GtkFactory {
    /// The handle of a rule and the place it holds (`.grip` and `.ord`): the handle, then the
    /// number of the place, in one line. The area paints the handle; the number is its child.
    pub(in crate::peers::factory) fn grip(&mut self, node: &ResolvedNode) -> GtkDiagram {
        let area = gtk4::DrawingArea::builder()
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .valign(gtk4::Align::Center)
            .build();
        area.set_draw_func(|area, cr, width, height| {
            let ink = area.color();
            cr.set_source_rgba(
                f64::from(ink.red()),
                f64::from(ink.green()),
                f64::from(ink.blue()),
                f64::from(ink.alpha()),
            );
            let (w, h) = (f64::from(width), f64::from(height));
            let radius = (w / 8.0).max(1.0);
            for column in [0.3, 0.7] {
                for row in [0.2, 0.5, 0.8] {
                    cr.arc(w * column, h * row, radius, 0.0, std::f64::consts::TAU);
                    let _ = cr.fill();
                }
            }
        });
        // The core's flow lays its children along the axis its hint names, so the number sits in
        // a box of its own and the handle stays beside it whatever that axis is.
        let line = gtk4::Box::new(
            gtk4::Orientation::Horizontal,
            px(GnomeHig.spacing(Spacing::Tight)),
        );
        let number = flow(gtk4::Orientation::Vertical);
        number.set_valign(gtk4::Align::Center);
        line.append(&area);
        line.append(&number);
        let built = Built::new(&line, TextSink::Kept).hosting(Slots::Flow(number), None);
        let core = self.core(node, built);
        finished(
            GtkDiagram {
                core,
                area,
                size: |_| (12, 16),
                picture: None,
            },
            node,
        )
    }

    /// The tile of an application: its launcher's icon when the theme has one, the generic
    /// executable mark otherwise, in the square the core sizes for the icon of a window row
    /// (`.app-ic`). The row names the application beside it, so the tile is a picture alone.
    ///
    /// The tile lies over the drawing area of the diagram, which GTK's profile names for the kind
    /// and which takes the size; the area paints nothing.
    /// The About mark: the real Tessera icon (`tessera-window` in the icon theme), never a
    /// drawn stand-in. The area keeps the diagram's size and accessible name; the image paints.
    pub(in crate::peers::factory) fn own_application_mark(
        &mut self,
        node: &ResolvedNode,
    ) -> GtkDiagram {
        let area = gtk4::DrawingArea::builder()
            .accessible_role(gtk4::AccessibleRole::Img)
            .build();
        area.update_state(&[gtk4::accessible::State::Hidden(node.decorative)]);
        let (side, _) = brand_mark_size(&DrawnValues::DEFAULT);
        let side = icon_pixels_for_artwork(side);
        let icon = gtk4::Image::builder()
            .icon_name(tessera_ui::WINDOW_ICON_NAME)
            .pixel_size(side)
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .build();
        icon.add_css_class("tessera-about-mark");
        let root = gtk4::Overlay::new();
        root.set_child(Some(&area));
        root.add_overlay(&icon);
        let name = TextSink::Name(area.clone().upcast());
        let mut built = Built::new(&area, name);
        built.root = root.upcast();
        let core = self.core(node, built);
        finished(
            GtkDiagram {
                core,
                area,
                size: brand_mark_size,
                picture: None,
            },
            node,
        )
    }

    pub(in crate::peers::factory) fn application_mark(
        &mut self,
        node: &ResolvedNode,
    ) -> GtkDiagram {
        let area = gtk4::DrawingArea::builder()
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .build();
        let glyph = match node.symbol {
            Some(Symbol::Application(glyph)) => Self::symbolic_app_glyph(glyph),
            _ => "",
        };
        let tile = application_icon(node.text.as_deref().unwrap_or_default(), glyph);
        let root = gtk4::Overlay::new();
        root.set_child(Some(&area));
        root.add_overlay(&tile);
        let mut built = Built::new(&area, TextSink::Kept);
        built.root = root.upcast();
        let core = self.core(node, built);
        finished(
            GtkDiagram {
                core,
                area,
                size: application_icon_size,
                picture: None,
            },
            node,
        )
    }

    /// Enter on `surface` presses the button the core names, whichever of the two is built first.
    pub(in crate::peers::factory) fn default_button(
        &mut self,
        surface: &gtk4::Widget,
        node: &ResolvedNode,
    ) {
        let Some(button) = node.default_button.clone() else {
            return;
        };
        match self.controls.get(&button) {
            Some(control) => make_default(surface, control),
            None => {
                self.defaults.insert(button, surface.downgrade());
            }
        }
    }
}
