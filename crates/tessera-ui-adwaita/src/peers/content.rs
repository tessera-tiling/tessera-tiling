// SPDX-License-Identifier: GPL-3.0-or-later
//! Realizing the inline content: chips, info and feedback lines, notes, colour swatches, buttons and menu buttons.

use super::*;
use tessera_ui::toolkit::layout::SizeRule;

impl AdwFactory {
    pub(super) fn realize_chip(&mut self, node: &ResolvedNode) -> AdwControl {
        self._style.apply_drawn(&node.drawn);
        let control = self.gtk.chip(node);
        let segment = node
            .parent
            .as_ref()
            .filter(|parent| self.segments.contains(*parent));
        if let Some(parent) = segment
            && let Some(button) = self
                .gtk
                .native(&node.id)
                .and_then(|widget| widget.downcast::<gtk4::ToggleButton>().ok())
        {
            if let Some(leader) = self
                .segment_leaders
                .get(parent)
                .and_then(glib::WeakRef::upgrade)
            {
                button.set_group(Some(&leader));
            } else {
                self.segment_leaders
                    .insert(parent.clone(), button.downgrade());
            }
        }
        if let Some(widget) = self.gtk.native(&node.id) {
            let fill = segment.is_some() && matches!(child(node).size, SizeRule::Fill);
            widget.set_hexpand(fill);
            widget.set_halign(if fill {
                gtk4::Align::Fill
            } else {
                gtk4::Align::Start
            });
            widget.set_valign(gtk4::Align::Center);
        }
        control.into()
    }

    pub(super) fn realize_info(&mut self, node: &ResolvedNode) -> AdwControl {
        if child(node).keeps_with_previous
            && let Some(parent) = node.parent.as_ref()
            && let Some(link) = self.links.get(parent).and_then(Weak::upgrade)
        {
            let label = gtk4::Label::builder()
                .label(node.text.as_deref().unwrap_or_default())
                .xalign(0.0)
                .valign(gtk4::Align::Center)
                .accessible_role(gtk4::AccessibleRole::Presentation)
                .build();
            label.add_css_class("dim-label");
            label.add_css_class("caption");
            let place = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            place.set_visible(false);
            let mut control = AdwControl::from(self.gtk.adopted_control(node, &place, false));
            control.suffix = Some(label.clone());
            let widget: gtk4::Widget = label.upcast();
            let mut suffixes = link.suffixes.borrow_mut();
            if !suffixes
                .iter()
                .any(|existing| existing.upgrade().as_ref() == Some(&widget))
            {
                suffixes.push(widget.downgrade());
            }
            drop(suffixes);
            link.show();
            // The relation and the lookup of the node resolve to the suffix the row carries:
            // the peer's own root never enters the window.
            if let Some(suffix) = control.suffix.as_ref() {
                self.gtk.rehome(&node.id, suffix);
            }
            return control;
        }
        let control = self.gtk.info(node);
        // The legend of a choice is a medium line; the gtk peer knows semibold and bold only.
        if child(node).weight == Weight::Medium
            && let Some(label) = self.gtk.native(&node.id).and_downcast::<gtk4::Label>()
        {
            let attributes = gtk4::pango::AttrList::new();
            attributes.insert(gtk4::pango::AttrInt::new_weight(
                gtk4::pango::Weight::Medium,
            ));
            label.set_attributes(Some(&attributes));
        }
        // The value of a row stays on the row's line: wrapped, it would stack under itself.
        if is_row_value(node)
            && let Some(label) = self.gtk.native(&node.id).and_downcast::<gtk4::Label>()
        {
            label.set_wrap(false);
        }
        control.into()
    }

    pub(super) fn realize_feedback(&mut self, node: &ResolvedNode) -> AdwControl {
        let control = self.gtk.feedback(node);
        if let Some(size) = child(node).text_size
            && let Some(widget) = self.gtk.native(&node.id)
        {
            widget.set_size_request(-1, size as i32);
        }
        control.into()
    }

    pub(super) fn realize_note(&mut self, node: &ResolvedNode) -> AdwControl {
        let link = node
            .parent
            .as_ref()
            .and_then(|parent| self.links.get(parent))
            .and_then(Weak::upgrade);
        let gtk = self.gtk.note(node);
        match link {
            Some(link) => {
                if let Some(widget) = self.gtk.native(&node.id) {
                    *link.note.borrow_mut() = Some((node.id.clone(), widget.downgrade()));
                }
                let control = Self::linked(gtk, Rc::clone(&link), Part::Subtitle, node);
                // The row of the link is already in place (an option radio): it carries the
                // note now, as `take_place` does for the rows that arrive later.
                let row = link.row.borrow().as_ref().and_then(glib::WeakRef::upgrade);
                if let Some(row) = row {
                    self.carried_subtitle(&link, &row);
                }
                control
            }
            None => gtk.into(),
        }
    }

    /// libadwaita has no colour picker of its own: the colour button is GTK's, which the Adwaita
    /// style (`accent-color`) already paints.
    pub(super) fn realize_color(&mut self, node: &ResolvedNode) -> AdwControl {
        self.gtk.color(node).into()
    }

    /// An action row titled by the node, with the button that acts at its end, when the button
    /// sits in a row; the button of a toast is the one the toast carries, and any other (a
    /// dialog, a notice, a bar) is the plain button. Pressing reports `Edit::Press`.
    pub(super) fn realize_button(&mut self, node: &ResolvedNode) -> AdwControl {
        if let Some(notice) = node
            .parent
            .as_ref()
            .and_then(|parent| self.notices.get(parent))
        {
            let notice = Rc::clone(notice);
            let mut control = AdwControl::from(self.gtk.button(node));
            notice.borrow_mut().action = Some((
                node.text.clone().unwrap_or_default(),
                Rc::new(self.gtk.reporter(node)),
                self.gtk.native(&node.id),
            ));
            queue(&notice, &self.adw);
            control.notice = Some((notice, self.adw.clone()));
            return control;
        }
        // The header bar of an `AdwDialog` draws the close button of the dialog; the node the
        // core keeps for it only answers the Escape.
        use tessera_ui::toolkit::realize::{
            DISCLOSURE_GAP, DISCLOSURE_ICON, action_row_title, direct_dialog_close,
        };
        if direct_dialog_close(node) {
            let control = self.gtk.button(node);
            if let Some(widget) = self.gtk.native(&node.id) {
                widget.set_visible(false);
            }
            return control.into();
        }
        // A button nested in a group of its own (the test of a notice) takes no list
        // row's place: only the control of a listed row becomes an action row, so a
        // reader meets a button where the tree keeps one.
        let takes_row_place = is_row_control(node)
            && node
                .parent
                .as_ref()
                .is_some_and(|parent| self.links.contains_key(parent));
        if !takes_row_place {
            let control = self.gtk.button(node);
            if node.look == Look::AddRow
                && let Some(widget) = self.gtk.native(&node.id)
            {
                widget.add_css_class("flat");
                widget.add_css_class("tessera-add-row");
                widget.set_hexpand(true);
                widget.set_halign(gtk4::Align::Fill);
                if let Some(row) = widget.parent().and_downcast::<gtk4::ListBoxRow>() {
                    row.add_css_class("tessera-add-row");
                }
            }
            return control.into();
        }
        let row = Self::row(node, "AdwActionRow");
        let button = gtk4::Button::new();
        button.set_valign(gtk4::Align::Center);
        if node.symbol == Some(Symbol::Disclosure) {
            let content = gtk4::Box::new(gtk4::Orientation::Horizontal, DISCLOSURE_GAP);
            content.append(&gtk4::Label::new(None));
            content.append(&gtk4::Image::from_icon_name(DISCLOSURE_ICON));
            button.set_child(Some(&content));
        }
        let send = self.gtk.reporter(node);
        button.connect_clicked(move |_| send(Edit::Press));
        self.adw.add(AddFunction::ActionRowAddPrefix, &row, &button);
        row.set_property("activatable-widget", &button);
        show(&row, node);
        let control = self.row_peer(node, row, None, Rc::default(), None);
        // An action row is its button and the note beside it: where the
        // row title only repeats the button's words, the label the row draws for them goes.
        if let Some(Row { widget, .. }) = &control.row {
            let title = widget.property::<String>("title");
            let title_at_start = action_row_title(&title, node.text.as_deref());
            if title_at_start == Some(true) {
                // A titled row keeps its title at the start and its button at the end.
                if let Some(parent) = button.parent().and_downcast::<gtk4::Box>() {
                    parent.remove(&button);
                }
                self.adw
                    .add(AddFunction::ActionRowAddSuffix, widget, &button);
                if node.text.is_some() && node.symbol != Some(Symbol::Disclosure) {
                    fill_card(widget);
                }
                fit_prefixes(widget);
            }
            if title_at_start == Some(false) {
                hide_drawn_title(widget);
                // The note follows the button instead of filling the row to its far edge.
                if let Some(text) =
                    find_widget_where::<gtk4::Box>(widget, &|b| b.has_css_class("title"))
                {
                    text.set_hexpand(false);
                    text.set_halign(gtk4::Align::Start);
                    if let Some(suffixes) =
                        find_widget_where::<gtk4::Box>(widget, &|b| b.has_css_class("suffixes"))
                    {
                        suffixes.set_hexpand(true);
                    }
                }
                // The wrap holding the button and its note packs them at their own widths.
            }
        }
        control
    }

    pub(super) fn realize_menu_button(&mut self, node: &ResolvedNode) -> AdwControl {
        self.gtk.menu_button(node).into()
    }
}
