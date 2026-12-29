// SPDX-License-Identifier: GPL-3.0-or-later
//! The glyphs of the GTK peers: themed and drawn icons, button glyphs, targets, sliders and banner glyphs.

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

/// The glyph a button or diagram draws for its symbol. A symbol with no glyph of its own draws none.
pub(super) fn icon_glyph(symbol: Option<Symbol>) -> Option<gtk4::Widget> {
    match symbol {
        Some(Symbol::Section(tessera_ui::preferences::navigation::SectionId::Rules)) => {
            Some(sliders_glyph().upcast())
        }
        // Any other section draws the icon its row of the sidebar draws.
        Some(Symbol::Section(section)) => Some(symbolic_icon(section.icon_name())),
        Some(Symbol::Plus) => Some(symbolic_icon("list-add-symbolic")),
        Some(Symbol::Copy) => Some(symbolic_icon("edit-copy-symbolic")),
        Some(Symbol::MoveEarlier) => {
            Some(stroked_glyph(&[&DesignValues::GTK_ICON_MOVE_EARLIER]).upcast())
        }
        Some(Symbol::MoveLater) => {
            Some(stroked_glyph(&[&DesignValues::GTK_ICON_MOVE_LATER]).upcast())
        }
        Some(Symbol::Clear) => Some(symbolic_icon("window-close-symbolic")),
        Some(Symbol::Edit) => Some(symbolic_icon("document-edit-symbolic")),
        Some(Symbol::Remove) => Some(symbolic_icon("user-trash-symbolic")),
        Some(Symbol::Target) => Some(target_glyph().upcast()),
        Some(Symbol::Level(level)) => Some(symbolic_icon(level_icon_name(level))),
        _ => None,
    }
}

/// A glyph of open strokes in the ink of its widget, 16 px square. Each stroke is a polyline on
/// the 24-unit grid, at the same 1.6-unit line.
pub(super) fn stroked_glyph(strokes: &'static [&'static [(f64, f64)]]) -> gtk4::DrawingArea {
    drawn_glyph(strokes, false)
}

/// A stroked glyph inside a circle: the mark of a granted or denied state.
pub(super) fn circled_glyph(strokes: &'static [&'static [(f64, f64)]]) -> gtk4::DrawingArea {
    drawn_glyph(strokes, true)
}

pub(super) fn drawn_glyph(
    strokes: &'static [&'static [(f64, f64)]],
    circled: bool,
) -> gtk4::DrawingArea {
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
        if circled {
            cr.arc(
                left + (DesignValues::GLYPH_GRID / 2.0) * scale,
                top + (DesignValues::GLYPH_GRID / 2.0) * scale,
                DesignValues::GLYPH_CIRCLE_RADIUS_ON_GRID * scale,
                0.0,
                std::f64::consts::TAU,
            );
            let _ = cr.stroke();
        }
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

pub(super) fn level_icon_name(level: Level) -> &'static str {
    match level {
        Level::Info => "dialog-information-symbolic",
        Level::Success => "emblem-ok-symbolic",
        Level::Warning => "dialog-warning-symbolic",
        Level::Failure => "dialog-error-symbolic",
    }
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

pub(super) fn target_glyph() -> gtk4::DrawingArea {
    let area = gtk4::DrawingArea::builder()
        .content_width(px(DesignValues::GLYPH_SIDE))
        .content_height(px(DesignValues::GLYPH_SIDE))
        .accessible_role(gtk4::AccessibleRole::Presentation)
        .build();
    area.set_draw_func(|area, cr, width, height| {
        let (w, h) = (f64::from(width), f64::from(height));
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let ink = area.color();
        cr.set_source_rgba(
            f64::from(ink.red()),
            f64::from(ink.green()),
            f64::from(ink.blue()),
            f64::from(ink.alpha()),
        );
        let side = w.min(h);
        let (cx, cy) = (w * 0.5, h * 0.5);
        cr.set_line_width(DesignValues::glyph_stroke_for_extent(side));
        cr.set_line_cap(gtk4::cairo::LineCap::Round);
        cr.arc(
            cx,
            cy,
            side * DesignValues::TARGET_CIRCLE_RADIUS_RATIO,
            0.0,
            std::f64::consts::TAU,
        );
        let _ = cr.stroke();
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let (inside, outside) = DesignValues::TARGET_TICK_RATIOS;
            cr.move_to(cx + dx * side * inside, cy + dy * side * inside);
            cr.line_to(cx + dx * side * outside, cy + dy * side * outside);
            let _ = cr.stroke();
        }
    });
    area
}

/// Three sliders, each with its knob: the mark of a rule.
pub(super) fn sliders_glyph() -> gtk4::DrawingArea {
    let area = gtk4::DrawingArea::builder()
        .content_width(px(DesignValues::GLYPH_SIDE))
        .content_height(px(DesignValues::GLYPH_SIDE))
        .accessible_role(gtk4::AccessibleRole::Presentation)
        .build();
    area.set_draw_func(|area, cr, width, height| {
        let (w, h) = (f64::from(width), f64::from(height));
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let ink = area.color();
        cr.set_source_rgba(
            f64::from(ink.red()),
            f64::from(ink.green()),
            f64::from(ink.blue()),
            f64::from(ink.alpha()),
        );
        cr.set_line_width(DesignValues::glyph_stroke_for_extent(h));
        cr.set_line_cap(gtk4::cairo::LineCap::Round);
        let (start, end) = DesignValues::RULES_TRACK_RATIOS;
        let (x0, x1) = (w * start, w * end);
        for (y, knob) in DesignValues::RULES_SLIDERS {
            let y = h * y;
            cr.move_to(x0, y);
            cr.line_to(x1, y);
            let _ = cr.stroke();
            cr.arc(
                x0 + (x1 - x0) * knob,
                y,
                h * DesignValues::RULES_KNOB_RADIUS_RATIO,
                0.0,
                std::f64::consts::TAU,
            );
            let _ = cr.fill();
        }
    });
    area
}

/// The glyph that leads a banner: the state of a listener or a permission is drawn as `⊘` or
/// `✓` (`.banner .ic`), any other symbol as a button draws it.
pub(super) fn banner_glyph(symbol: Option<Symbol>) -> Option<gtk4::Widget> {
    banner_icon_name(symbol)
        .map(symbolic_icon)
        .or_else(|| icon_glyph(symbol))
}

pub(super) fn banner_icon_name(symbol: Option<Symbol>) -> Option<&'static str> {
    match tessera_ui::toolkit::emphasis::banner_mark(symbol) {
        Some(Symbol::StatusDenied) => Some("action-unavailable-symbolic"),
        Some(Symbol::StatusGranted) => Some("emblem-ok-symbolic"),
        Some(Symbol::Level(level)) => Some(level_icon_name(level)),
        _ => None,
    }
}
