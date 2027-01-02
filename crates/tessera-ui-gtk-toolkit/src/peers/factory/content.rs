// SPDX-License-Identifier: GPL-3.0-or-later
//! Realizing the content nodes: diagrams, previews, notes, feedback and info lines, banners and tables.

use super::*;
use tessera_ui::toolkit::design_values::DesignValues;

impl GtkFactory {
    pub(super) fn realize_diagram(&mut self, node: &ResolvedNode) -> GtkDiagram {
        if node.symbol == Some(Symbol::Grip) {
            return self.grip(node);
        }
        if matches!(node.symbol, Some(Symbol::Application(_))) {
            return self.application_mark(node);
        }
        if matches!(
            node.symbol,
            Some(Symbol::OwnApplication | Symbol::BrandMark)
        ) {
            return self.own_application_mark(node);
        }
        // A hand-written condition is tagged with a pill that says so, not a code mark.
        if node.symbol == Some(Symbol::Regex) {
            let label = gtk4::Label::builder()
                .label(node.accessible_name.as_deref().unwrap_or_default())
                .halign(gtk4::Align::Start)
                .valign(gtk4::Align::Center)
                .css_classes([pill_class(Look::Tag(TagTone::Muted)).unwrap_or_default()])
                .build();
            let area = gtk4::DrawingArea::new();
            let mut built = Built::new(&label, TextSink::Name(label.clone().upcast()));
            built.root = label.upcast();
            let core = self.core(node, built);
            return finished(
                GtkDiagram {
                    core,
                    area,
                    size: |_| (0, 0),
                    picture: None,
                    symbol_node: None,
                },
                node,
            );
        }
        let symbol = node
            .diagram
            .is_none()
            .then(|| self.symbol_widget(node))
            .flatten();
        if node.diagram.is_none()
            && let Some(glyph) = symbol
                .as_ref()
                .map(|(area, _)| area.clone().upcast())
                .or_else(|| icon_glyph(node.symbol))
        {
            let area = gtk4::DrawingArea::builder()
                .accessible_role(picture_role(node))
                .css_classes(["row-diagram"])
                .build();
            let root = gtk4::Overlay::new();
            let tiled = node.look == Look::IconTile;
            if tiled {
                let side = px(node.drawn.icon_tile().side);
                root.add_css_class("tessera-icon-tile");
                root.set_size_request(side, side);
                root.set_halign(gtk4::Align::Center);
                root.set_valign(gtk4::Align::Center);
                root.set_accessible_role(gtk4::AccessibleRole::Presentation);
                area.set_accessible_role(gtk4::AccessibleRole::Presentation);
                glyph.set_accessible_role(gtk4::AccessibleRole::Presentation);
                glyph.set_halign(gtk4::Align::Center);
                glyph.set_valign(gtk4::Align::Center);
            }
            root.set_child(Some(&area));
            root.add_overlay(&glyph);
            root.set_measure_overlay(&glyph, true);
            let mut built = Built::new(&area, TextSink::Name(area.clone().upcast()));
            built.root = root.upcast();
            built.symbol = symbol;
            let core = self.core(node, built);
            return finished(
                GtkDiagram {
                    core,
                    area,
                    size: if tiled {
                        |drawn| {
                            let side = px(drawn.icon_tile().side);
                            (side, side)
                        }
                    } else {
                        |_| {
                            let side = px(DesignValues::GLYPH_SIDE);
                            (side, side)
                        }
                    },
                    picture: None,
                    symbol_node: None,
                },
                node,
            );
        }
        let area = gtk4::DrawingArea::builder()
            .accessible_role(picture_role(node))
            .css_classes(["row-diagram"])
            .build();
        let name = TextSink::Name(area.clone().upcast());
        let picture = self.picture(&area);
        self.diagram_of(node, area, name, diagram_size, None, Some(picture))
    }

    pub(super) fn realize_preview(&mut self, node: &ResolvedNode) -> GtkDiagram {
        if node.id.surface() == TreeSurface::Hud {
            let paint: Painter =
                Box::new(hud::thumbnail_painter(node.clone(), Rc::clone(&self.style)));
            return self.diagram_of(
                node,
                hud::thumbnail(node.accessible_name.as_deref()),
                TextSink::Kept,
                hud::thumbnail_size,
                Some(paint),
                None,
            );
        }
        // The picture is as tall as its width asks: a card taller than it must not stretch it.
        let area = gtk4::DrawingArea::builder()
            .accessible_role(picture_role(node))
            .hexpand(true)
            .valign(gtk4::Align::Start)
            .css_classes(["tessera-preview"])
            .build();
        let name = TextSink::Name(area.clone().upcast());
        let picture = self.picture(&area);
        self.diagram_of(node, area, name, preview_size, None, Some(picture))
    }

    pub(super) fn realize_note(&mut self, node: &ResolvedNode) -> GtkControl {
        let label = secondary_line();
        if node.level == Level::Failure {
            // A refusal is an error, not a hint: the error ink instead of the dim secondary
            // one. The caption size stays: the core reapplies the text-role size on update.
            label.remove_css_class(SECONDARY_CLASS);
            label.add_css_class("error");
        } else if child(node).text == Some(Text::Body) {
            // Body text keeps the body size: the caption class of a note would add a second size.
            label.remove_css_class("caption");
        }
        if node.level != Level::Failure && child(node).ink == Some(Color::Text) {
            // The core asks for the text ink: the secondary one would not read on its fill.
            label.remove_css_class(SECONDARY_CLASS);
        }
        if node
            .parent
            .as_ref()
            .and_then(|parent| self.placed.get(parent))
            .is_some_and(|(kind, _)| *kind == NodeKind::Footer)
        {
            label.add_css_class(FOOTER_REASON_CLASS);
        }
        if let Some(text) = child(node).text {
            label.set_size_request(-1, px(self.table.text(text)));
        }
        // A text that names where it wraps wraps after that many characters.
        if let Some(chars) = child(node).wrap_at {
            label.set_max_width_chars(px(self.table.metric(chars)));
        }
        limit_lines(&label, node);
        // The title of a banner reads above its lines (`.banner strong`).
        if node.heading.is_some() {
            label.add_css_class("tessera-banner-title");
        }
        let mut built = Built::new(&label, TextSink::Label(label.clone()));
        if child(node).wrap_at.is_some() {
            let holder = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            holder.append(&label);
            let layout: crate::preferences::pictures::picture::ColumnLayout =
                gtk4::glib::Object::new();
            layout.set_natural(true);
            layout.set_start(true);
            holder.set_layout_manager(Some(layout));
            built.root = holder.upcast();
            built.native = Some(label.clone().upcast());
        }
        // The sign of a reason stands before its first word, in the room the core keeps for it.
        let room = tessera_ui::toolkit::layout::sign_room(node.kind, node.symbol, &self.table);
        let symbol = (room > 0).then(|| self.symbol_widget(node)).flatten();
        if room > 0
            && let Some(sign) = symbol
                .as_ref()
                .map(|(area, _)| area.clone().upcast())
                .or_else(|| icon_glyph(node.symbol))
        {
            let side = px(self.table.metric(Measure::IconSide));
            sign.set_size_request(side, side);
            sign.set_valign(gtk4::Align::Start);
            sign.add_css_class("error");
            let line = gtk4::Box::new(gtk4::Orientation::Horizontal, px(room) - side);
            line.append(&sign);
            line.append(&built.root);
            built.root = line.upcast();
            built.native = Some(label.upcast());
            built.symbol = symbol;
        }
        self.control(node, built)
    }

    pub(super) fn realize_feedback(&mut self, node: &ResolvedNode) -> GtkControl {
        let built = self.adopted_or(node, feedback_line);
        if let Some(text) = child(node).text {
            built
                .control
                .set_size_request(-1, px(self.table.text(text)));
        }
        // line is CSS, which a screen reader never sees.
        if let Some(control) = node
            .parent
            .as_ref()
            .and_then(|row| self.controls.get(&row.child("control")))
        {
            common::mark_invalid(control, true);
            common::set_error_message(control, &built.control);
            control.add_css_class("error");
            let control = control.downgrade();
            built
                .control
                .connect_notify_local(Some("parent"), move |line, _| {
                    if line.parent().is_none()
                        && let Some(control) = control.upgrade()
                    {
                        common::mark_invalid(&control, false);
                        common::clear_error_message(&control);
                        control.remove_css_class("error");
                    }
                });
        }
        self.control(node, built)
    }

    pub(super) fn realize_info(&mut self, node: &ResolvedNode) -> GtkControl {
        // A line of the HUD card names its drawn text: its type is the card's, not the page's.
        if node.drawn_text.is_some() {
            let label = hud::line(node);
            let mut built = Built::new(&label, TextSink::Label(label.clone()));
            if node.drawn_text == Some(tessera_ui::toolkit::names::DrawnText::HudTitle) {
                built.root = hud::with_room_for_a_sign(&label).upcast();
                built.native = Some(label.upcast());
            }
            return self.control(node, built);
        }
        // A card title or section heading: its role and level are what a reader navigates by.
        // A pill is a fact, never a heading, whatever size its text takes.
        if let Some(heading) = tessera_ui::toolkit::component::gtk_info_heading(
            node.heading,
            child(node).text,
            pill_class(node.look).is_some(),
            node.page_title,
        ) {
            let title = common::heading_with_level("", i32::from(heading.level));
            // `.detail h3`: the title of a detail card reads at 1.15 em of the body text,
            // not at the body size of every other heading.
            if matches!(child(node).text, Some(Text::CardTitle)) {
                title.add_css_class(CARD_TITLE_CLASS);
            }
            // The name of a group is one line, however narrow its column: it asks its own width
            // and the controls below take the rest (`.knobs h3`). A name longer than the window
            // is cut at the end (the peer gives it a tooltip with the whole name) and never widens the window.
            title.set_wrap(!heading.ellipsize_end);
            if heading.ellipsize_end {
                title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            }
            title.set_visible(heading.visible);
            // The page declares the weight of its heading (`.group>h3`, `WEIGHT_BOLD`); a heading
            // that asks for none reads in the weight of every heading of its level.
            let weight = match node.heading {
                Some(_) => node.heading_weight(heading.level),
                None => child(node).weight,
            };
            if !matches!(weight, Weight::Regular) {
                common::weight(
                    &title,
                    gtk4::pango::Weight::__Unknown(i32::from(weight.css())),
                );
            }
            // A muted heading (`.knobs h4`) reads in the secondary ink.
            if node.look == Look::Muted {
                title.add_css_class(SECONDARY_CLASS);
            }
            return self.control(node, Built::new(&title, TextSink::Label(title.clone())));
        }
        // The line is body text: the caption style of a note would add a second size.
        let label = secondary_line();
        label.remove_css_class("caption");
        // An info line is the page's own words, in the primary ink; a note keeps the secondary one.
        label.remove_css_class(SECONDARY_CLASS);
        if node.look == tessera_ui::toolkit::component::Look::Here {
            label.set_hexpand(true);
            label.set_halign(gtk4::Align::End);
        }
        if child(node).ink == Some(Color::Accent) {
            label.add_css_class("tessera-info-accent");
        }
        if let Some(class) = pill_class(node.look) {
            label.add_css_class(class);
            // A tag whose node asks for the text ink (`.pro-status`) reads as text.
            if matches!(node.look, Look::Tag(_)) && child(node).ink == Some(Color::Text) {
                label.add_css_class("tessera-pill-ink");
            }
            // A pill is one line, however narrow its row; a command may take more.
            use tessera_ui::toolkit::component::{PillPlacement, pill_text_layout};
            let (placement, wraps) = pill_text_layout(node.look, child(node).wraps);
            label.set_wrap(wraps);
            let align = match placement {
                PillPlacement::End => gtk4::Align::End,
                PillPlacement::Start => gtk4::Align::Start,
                PillPlacement::Fill => {
                    label.set_hexpand(true);
                    gtk4::Align::Fill
                }
            };
            label.set_halign(align);
        }
        if let Some(text) = child(node).text {
            label.set_size_request(-1, px(self.table.text(text)));
        }
        // The page declares a heavier line (the tester's legend, the verdict's words).
        match child(node).weight {
            Weight::Regular => {}
            weight => common::weight(
                &label,
                gtk4::pango::Weight::__Unknown(i32::from(weight.css())),
            ),
        }
        limit_lines(&label, node);
        // A text that only pictures what its row says is not read (`picture_role`).
        if node.decorative {
            label.set_accessible_role(gtk4::AccessibleRole::Presentation);
        }
        self.control(node, Built::new(&label, TextSink::Label(label.clone())))
    }

    pub(super) fn realize_banner(&mut self, node: &ResolvedNode) -> GtkControl {
        let symbol = self.symbol_widget(node);
        let glyph = symbol.as_ref().map(|(area, _)| area.clone().upcast());
        let mut built = banner_strip(node, glyph);
        built.symbol = symbol;
        self.control(node, built)
    }

    pub(super) fn realize_table(&mut self, node: &ResolvedNode) -> GtkControl {
        let built = rows(gtk4::SelectionMode::None);
        // A table the core draws boxed (`.matrix`) is framed like a boxed list.
        if node.look == Look::Boxed {
            built.root.add_css_class("tessera-boxed");
        }
        self.control(node, built)
    }
}
