// SPDX-License-Identifier: GPL-3.0-or-later
//! Symbol pictures and the remaining native extension and link glyphs.

use super::*;
use tessera_ui::toolkit::design_values::DesignValues;

impl GtkFactory {
    pub(super) fn symbol_widget(
        &self,
        node: &ResolvedNode,
    ) -> Option<(gtk4::DrawingArea, Rc<RefCell<ResolvedNode>>)> {
        use tessera_ui::EnvironmentAppearance;
        use tessera_ui::preview::artwork::SymbolPictureContext;
        use tessera_ui::toolkit::names::ColorScheme;

        let context = SymbolPictureContext::of(
            node,
            &crate::preferences::style::GtkThemePalette,
            ColorScheme::Light,
            false,
            self.design,
            false,
            1.0,
            &self.table,
        );
        node.symbol_picture(context)?;
        let area = gtk4::DrawingArea::builder()
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .content_width(context.artwork.size.0.round() as i32)
            .content_height(context.artwork.size.1.round() as i32)
            .accessible_role(gtk4::AccessibleRole::Presentation)
            .build();
        let current = Rc::new(RefCell::new(node.clone()));
        let held = Rc::clone(&current);
        let table = self.table.clone();
        let design = self.design;
        area.set_draw_func(move |area, cr, width, height| {
            let node = held.borrow();
            let scheme = if crate::preferences::style::is_dark(area) {
                ColorScheme::Dark
            } else {
                ColorScheme::Light
            };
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
        Some((area, current))
    }
}

/// Extension sections retain their registered theme icon.
pub(super) fn icon_glyph(symbol: Option<Symbol>) -> Option<gtk4::Widget> {
    match symbol {
        Some(Symbol::Section(
            section @ tessera_ui::preferences::navigation::SectionId::Contributed(_),
        )) => Some(symbolic_icon(section.icon_name())),
        _ => None,
    }
}

/// A glyph of open strokes in the ink of its widget, 16 px square. Each stroke is a polyline on
/// the 24-unit grid, at the same 1.6-unit line.
pub(super) fn stroked_glyph(strokes: &'static [&'static [(f64, f64)]]) -> gtk4::DrawingArea {
    let area = gtk4::DrawingArea::builder()
        .content_width(px(DesignValues::GLYPH_SIDE))
        .content_height(px(DesignValues::GLYPH_SIDE))
        .accessible_role(gtk4::AccessibleRole::Presentation)
        .build();
    area.set_draw_func(move |area, cr, width, height| {
        let side = f64::from(width.min(height));
        if side <= 0.0 {
            return;
        }
        let scale = side / DesignValues::GLYPH_GRID;
        let (left, top) = (
            (f64::from(width) - side) / 2.0,
            (f64::from(height) - side) / 2.0,
        );
        let ink = area.color();
        cr.set_source_rgba(
            f64::from(ink.red()),
            f64::from(ink.green()),
            f64::from(ink.blue()),
            f64::from(ink.alpha()),
        );
        cr.set_line_width(DesignValues::gtk_glyph_stroke(scale));
        cr.set_line_cap(gtk4::cairo::LineCap::Round);
        cr.set_line_join(gtk4::cairo::LineJoin::Round);
        for stroke in strokes {
            for (index, (x, y)) in stroke.iter().enumerate() {
                let (x, y) = (left + x * scale, top + y * scale);
                if index == 0 {
                    cr.move_to(x, y);
                } else {
                    cr.line_to(x, y);
                }
            }
            let _ = cr.stroke();
        }
    });
    area
}

pub(super) fn symbolic_icon(name: &str) -> gtk4::Widget {
    gtk4::Image::builder()
        .icon_name(name)
        .accessible_role(gtk4::AccessibleRole::Presentation)
        .build()
        .upcast()
}

pub(super) fn attach_button_glyph(button: &gtk4::Button, glyph: &gtk4::Widget, start: bool) {
    let content = gtk4::Box::new(gtk4::Orientation::Horizontal, row_gap());
    content.set_halign(if start {
        gtk4::Align::Start
    } else {
        gtk4::Align::Center
    });
    let label = gtk4::Label::new(None);
    label.set_wrap(false);
    content.append(glyph);
    content.append(&label);
    button.set_child(Some(&content));
    let guard = Rc::new(Cell::new(false));
    button.connect_notify_local(Some("label"), {
        let (content, label, guard) = (content.clone(), label.clone(), Rc::clone(&guard));
        move |btn, _| {
            if guard.replace(true) {
                return;
            }
            label.set_text(&btn.label().unwrap_or_default());
            btn.set_child(Some(&content));
            guard.set(false);
        }
    });
}
