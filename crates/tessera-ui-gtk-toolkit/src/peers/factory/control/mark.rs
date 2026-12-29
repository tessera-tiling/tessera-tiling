// SPDX-License-Identifier: GPL-3.0-or-later
//! The marks a control carries: the drag grip, the application icon of a row and the default button of a window.

use super::*;
use tessera_ui::toolkit::design_values::DesignValues;

impl GtkFactory {
    /// The handle of a rule and the place it holds (`.grip` and `.ord`): the handle, then the
    /// number of the place, in one line. The area paints the handle; the number is its child.
    pub(in crate::peers::factory) fn grip(&mut self, node: &ResolvedNode) -> GtkDiagram {
        let area = gtk4::DrawingArea::builder()
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .valign(gtk4::Align::Center)
            .build();
        let current = Rc::new(RefCell::new(node.clone()));
        let held = Rc::clone(&current);
        let table = self.table.clone();
        let design = self.design;
        area.set_draw_func(move |area, cr, width, height| {
            use tessera_ui::EnvironmentAppearance;
            use tessera_ui::preview::artwork::SymbolPictureContext;
            use tessera_ui::toolkit::names::ColorScheme;
            let dark = crate::preferences::style::is_dark(area);
            let scheme = if dark {
                ColorScheme::Dark
            } else {
                ColorScheme::Light
            };
            let node = held.borrow();
            let context = SymbolPictureContext::of(
                &node,
                &crate::preferences::style::GtkThemePalette,
                scheme,
                crate::preferences::GtkEnvironmentAppearance.prefers_high_contrast(),
                design,
                area.direction() == gtk4::TextDirection::Rtl,
                f64::from(area.scale_factor()),
                &table,
            );
            if let Some(image) = node
                .symbol_picture(context)
                .and_then(|picture| picture.raster())
                && let Some(surface) = crate::preferences::pictures::artwork_surface(
                    image.width,
                    image.height,
                    image.rgba,
                )
            {
                crate::preferences::pictures::draw_artwork_surface(
                    cr,
                    &surface,
                    f64::from(width),
                    f64::from(height),
                );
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
                size: |_| DesignValues::GRIP_SIZE,
                picture: None,
                symbol_node: Some(current),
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
    /// The HUD keeps its application badge; About and Welcome draw the neutral mark.
    pub(in crate::peers::factory) fn own_application_mark(
        &mut self,
        node: &ResolvedNode,
    ) -> GtkDiagram {
        let area = gtk4::DrawingArea::builder()
            .accessible_role(picture_role(node))
            .build();
        let on_card = node.id.surface() == TreeSurface::Hud;
        let size: fn(&DrawnValues) -> (i32, i32) = if on_card {
            hud::mark_size
        } else {
            brand_mark_size
        };
        let current = (!on_card).then(|| Rc::new(RefCell::new(node.clone())));
        if let Some(held) = current.clone() {
            let table = self.table.clone();
            let design = self.design;
            area.add_css_class("tessera-about-mark");
            area.set_draw_func(move |area, cr, width, height| {
                use tessera_ui::EnvironmentAppearance;
                use tessera_ui::preview::artwork::SymbolPictureContext;
                use tessera_ui::toolkit::names::ColorScheme;
                let scheme = if crate::preferences::style::is_dark(area) {
                    ColorScheme::Dark
                } else {
                    ColorScheme::Light
                };
                let node = held.borrow();
                let context = SymbolPictureContext::of(
                    &node,
                    &crate::preferences::style::GtkThemePalette,
                    scheme,
                    crate::preferences::GtkEnvironmentAppearance.prefers_high_contrast(),
                    design,
                    area.direction() == gtk4::TextDirection::Rtl,
                    f64::from(area.scale_factor()),
                    &table,
                );
                if let Some(image) = node
                    .symbol_picture(context)
                    .and_then(|picture| picture.raster())
                    && let Some(surface) = crate::preferences::pictures::artwork_surface(
                        image.width,
                        image.height,
                        image.rgba,
                    )
                {
                    crate::preferences::pictures::draw_artwork_surface(
                        cr,
                        &surface,
                        f64::from(width),
                        f64::from(height),
                    );
                }
            });
        }
        let root = gtk4::Overlay::builder().can_target(!on_card).build();
        root.set_child(Some(&area));
        if on_card {
            root.add_overlay(&crate::hud::badge());
        }
        let name = TextSink::Name(area.clone().upcast());
        let mut built = Built::new(&area, name);
        built.root = root.upcast();
        let core = self.core(node, built);
        finished(
            GtkDiagram {
                core,
                area,
                size,
                picture: None,
                symbol_node: current,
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
        let tile = application_icon(node.text.as_deref().unwrap_or_default());
        let symbol = if tile.is_none() {
            self.symbol_widget(node)
        } else {
            None
        };
        let root = gtk4::Overlay::new();
        root.add_css_class("tessera-area-icon");
        root.set_child(Some(&area));
        if let Some(tile) = tile {
            root.add_overlay(&tile);
        } else if let Some((glyph, _)) = &symbol {
            root.add_overlay(glyph);
            root.set_measure_overlay(glyph, true);
        }
        let mut built = Built::new(&area, TextSink::Kept);
        built.root = root.upcast();
        built.symbol = symbol;
        let core = self.core(node, built);
        finished(
            GtkDiagram {
                core,
                area,
                size: application_icon_size,
                picture: None,
                symbol_node: None,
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
