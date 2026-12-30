// SPDX-License-Identifier: GPL-3.0-or-later
//! Core: what every GTK peer shares, the node it realizes, the value it shows and how it updates, moves and goes away.

use super::*;

/// The node ids that have a container, shared by the factory and its peers.
pub(super) type Registry = Rc<RefCell<HashMap<NodeId, Rc<Host>>>>;

/// The value a control last showed (written by the tree) or reported (read from the user).
/// A native signal is reported only when it carries another value: GLib may deliver the
/// signal of a quiet write after the quiet flag is reset, and the echo is no user edit.
#[derive(Clone, Default)]
pub(super) struct ValueGuard(Rc<RefCell<Option<Edit>>>);

impl ValueGuard {
    pub(super) fn is_shown(&self, input: &Edit) -> bool {
        self.0.borrow().as_ref() == Some(input)
    }

    /// A toggle, a choice and a number are kept. A text is not: an Enter on an unchanged entry
    /// reports the same text again on purpose; a press carries no value.
    pub(super) fn remember(&self, input: &Edit) {
        if matches!(input, Edit::Toggle(_) | Edit::Choice(_) | Edit::Number(_)) {
            *self.0.borrow_mut() = Some(input.clone());
        }
    }
}

/// What every peer is made of: the widget the parent holds, the container of its children and
/// the text it shows.
pub(super) struct Core {
    pub(super) id: NodeId,
    pub(super) widget: gtk4::Widget,
    pub(super) text: TextSink,
    pub(super) own: Option<Rc<Host>>,
    pub(super) parent: Option<Rc<Host>>,
    pub(super) registry: Registry,
    pub(super) style: Rc<factory::Style>,
    pub(super) text_class: Option<[&'static str; 2]>,
    /// Set while the realization writes a value into a native control, so the signal that
    /// write fires sends no event.
    pub(super) quiet: Rc<Cell<bool>>,
    pub(super) guard: ValueGuard,
    /// How many entries of its drop-down come before the options of a choice: the one entry
    /// that stands for "none chosen" (a drop-down always has an item selected).
    pub(super) placeholder: Option<Rc<Cell<usize>>>,
    /// The table of the look that draws the window.
    pub(super) table: LookTable,
    /// Whether the control has a description this peer wrote, to take it away once the node has
    /// none.
    pub(super) described: Cell<bool>,
    /// The widget the factory relates to the notes of the node.
    pub(super) control: gtk4::Widget,
    pub(super) symbol: Option<(gtk4::DrawingArea, Rc<RefCell<ResolvedNode>>)>,
    pub(super) design: Design,
}

/// Sets the first `code` in the text of `label` in the fixed-width family at nine tenths of the
/// size (`.group>.hint code`: `font: .9em monospace`).
pub(super) fn set_code_run(label: &gtk4::Label, shown: &str, code: &str) {
    use gtk4::pango;
    let Some(start) = shown.find(code) else {
        return;
    };
    let (start, end) = (start as u32, (start + code.len()) as u32);
    let attrs = pango::AttrList::new();
    let mut family = pango::AttrString::new_family(GnomeHig.text_class(Text::Mono));
    let mut scale = pango::AttrFloat::new_scale(f64::from(Text::Mono.em_permille()) / 1000.0);
    family.set_start_index(start);
    family.set_end_index(end);
    scale.set_start_index(start);
    scale.set_end_index(end);
    let mut together = pango::AttrInt::new_allow_breaks(false);
    together.set_start_index(start);
    together.set_end_index(end);
    attrs.insert(together);
    attrs.insert(family);
    attrs.insert(scale);
    label.set_attributes(Some(&attrs));
}

impl Core {
    pub(super) fn update(&mut self, node: &ResolvedNode) {
        self.style.sync(&node.drawn);
        if let Some((area, current)) = &self.symbol {
            let context = tessera_ui::preview::artwork::SymbolPictureContext::of(
                node,
                &crate::preferences::style::GtkThemePalette,
                tessera_ui::toolkit::names::ColorScheme::Light,
                false,
                self.design,
                false,
                1.0,
                &self.table,
            );
            area.set_content_width(context.artwork.size.0.round() as i32);
            area.set_content_height(context.artwork.size.1.round() as i32);
            current.replace(node.clone());
            area.queue_draw();
        }
        if node.kind == NodeKind::Banner {
            factory::update_banner(&self.widget, node);
        }
        // The node's text is visible even when a label has a different accessible name.
        let shown = node.text.as_deref().unwrap_or_default();
        self.text.set(shown);
        if let TextSink::Toggle(button) = &self.text {
            if let Some(summary) = &node.summary {
                let content = button
                    .child()
                    .and_downcast::<gtk4::Box>()
                    .unwrap_or_else(|| {
                        let content = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                        let title = gtk4::Label::new(Some(shown));
                        title.add_css_class("heading");
                        let subtitle = gtk4::Label::new(None);
                        subtitle.add_css_class("caption");
                        content.append(&title);
                        content.append(&subtitle);
                        button.set_child(Some(&content));
                        content
                    });
                if let Some(subtitle) = content.last_child().and_downcast::<gtk4::Label>() {
                    subtitle.set_text(summary);
                }
            } else if button.child().is_some_and(|child| child.is::<gtk4::Box>()) {
                button.set_label(shown);
            }
        }
        if let (TextSink::Label(label), Some(code)) = (&self.text, node.code.as_deref()) {
            set_code_run(label, shown, code);
        }
        if let TextSink::Label(label) = &self.text {
            let name = node.accessible_name.as_deref().unwrap_or(shown);
            label.update_property(&[gtk4::accessible::Property::Label(name)]);
            if label.ellipsize() != gtk4::pango::EllipsizeMode::None {
                // A cut line keeps its whole text reachable.
                label.set_tooltip_text(Some(shown));
            }
        }
        if let (TextSink::Label(label), Some(_)) = (&self.text, factory::pill_class(node.look)) {
            // The tag shows the fact (or "unknown"); the tooltip names what it states.
            let name = tessera_ui::toolkit::component::pill_tooltip(node);
            label.set_tooltip_text(name);
            if matches!(
                tessera_ui::toolkit::component::pill_text_layout(node.look, false).0,
                tessera_ui::toolkit::component::PillPlacement::Fill
            ) {
                // `.codeline code { flex: 1 }`: the command takes what the Copy button leaves.
                label.set_hexpand(true);
            }
            // A reader hears what the tag states with its value, not the bare value.
            if let Some(name) = name {
                label.update_property(&[gtk4::accessible::Property::Label(&format!(
                    "{name}: {shown}"
                ))]);
            }
        }
        self.remember_shown(node);
        self.quiet.set(true);
        self.show_value(node);
        self.quiet.set(false);
        // A heading that keeps the body role of a fact reads in the style of its level, as a
        // group's title does: the body class would make it smaller and regular.
        self.restyle_text(
            child_form(&node.layout, false)
                .text
                .filter(|role| node.heading.is_none() || *role != Text::Body),
            node.drawn_text.is_some() || factory::pill_class(node.look).is_some(),
        );
        if let (Some(own), Position::Container(_)) = (&self.own, node.position) {
            if node.kind == NodeKind::AreaBoard {
                own.board_margin.set(0);
            }
            own.apply_hint(node);
        }
        if let Some(parent) = &self.parent {
            parent.restyle(node);
        }
        if let Some(window) = self.widget.downcast_ref::<gtk4::Window>() {
            match child_form(&node.layout, false).size {
                SizeRule::AtMost(measure) => {
                    window.set_default_size(px(self.table.metric(measure)), UNSET_SIZE);
                }
                // A window that fills opens as wide as the window that owns it.
                SizeRule::Fill => {
                    if let Some(width) = owner_width(window) {
                        window.set_default_size(width, UNSET_SIZE);
                    }
                }
                _ => {}
            }
        }
    }

    /// The value the node shows is the value the guard holds, whatever widget draws it: a look's
    /// own row (an adopted widget) writes it itself and reports through the same guard, so a
    /// later edit back to this value is still a change.
    pub(super) fn remember_shown(&self, node: &ResolvedNode) {
        if let Some(chosen) = node.selected {
            self.guard.remember(&Edit::Choice(chosen));
        }
        match &node.state {
            NodeState::Checked(on) => self.guard.remember(&Edit::Toggle(*on)),
            NodeState::Number(number) => self.guard.remember(&Edit::Number(number.value)),
            _ => {}
        }
    }

    /// Shows whether the user can act on a control node, its options and its value. The
    /// signals these writes fire are quiet: the tree set them, the user did not.
    pub(super) fn show_value(&self, node: &ResolvedNode) {
        let control = match &self.text {
            TextSink::Row(_, control) => control.clone(),
            TextSink::Fold(fold) => {
                fold.show(node);
                fold.toggle.clone().upcast()
            }
            TextSink::Button(button) => button.clone().upcast(),
            TextSink::Check(check) => check.clone().upcast(),
            TextSink::Toggle(toggle) => toggle.clone().upcast(),
            TextSink::Entry(entry) => entry.clone().upcast(),
            TextSink::Name(control) | TextSink::Tooltip(control) | TextSink::Related(control) => {
                control.clone()
            }
            _ => return,
        };
        control.set_sensitive(node.enabled);
        // A disabled control tells why: the core's reason is its tooltip meanwhile.
        if !node.enabled
            && matches!(self.text, TextSink::Tooltip(_) | TextSink::Related(_))
            && let Some(reason) = &node.disabled_reason
        {
            control.set_tooltip_text(Some(reason));
        }
        watch_stops(&control);
        if let Some(dropdown) = control.downcast_ref::<gtk4::DropDown>() {
            // A drop-down cannot show "none chosen": its first entry then says what the
            // control does, and picking it reports nothing.
            let none = node.selected.is_none();
            let mut texts: Vec<&str> = Vec::new();
            if none {
                texts.push(node.text.as_deref().unwrap_or_default());
            }
            texts.extend(node.options.iter().map(|o| o.text.as_str()));
            // The model is set again only when the texts changed: a new model closes the
            // pop-up the reader has open and drops its selection.
            if !lists(dropdown, &texts) {
                dropdown.set_model(Some(&gtk4::StringList::new(&texts)));
            }
            if let Some(placeholder) = &self.placeholder {
                placeholder.set(usize::from(none));
            }
            // The entry that names the control is no option: a driver that picks option N reads this.
            if none {
                dropdown.add_css_class("tessera-choice-unset");
            } else {
                dropdown.remove_css_class("tessera-choice-unset");
            }
            // Nothing chosen shows the entry that names the control: a drop-down holds no
            // "no selection" while it lists one, so the readback maps that entry to no option.
            let at = node.selected.map_or(Some(0), |at| u32::try_from(at).ok());
            dropdown.set_selected(at.unwrap_or(gtk4::INVALID_LIST_POSITION));
        }
        // After the model: a drop-down rewrites its own name when the choice changes.
        // A row title is the control's name via `LabelledBy`; a row with no title text has no
        // such name, so the name of the node stands, and so does a name the core declares apart
        // from the title (a number's unit: "Minimum width (px)"): it replaces the relation.
        let titled = matches!(
            &self.text,
            TextSink::Row(label, _)
                if !label.text().is_empty() && Some(label.text().as_str()) == node.accessible_name.as_deref()
        );
        if !titled && let Some(name) = &node.accessible_name {
            name_control(&control, name);
        }
        // The description the core gives the control (a box's unit, then its notes). A control
        // with no description of its own is also related to its notes (`DescribedBy`). When the
        // node has none left, what this peer wrote goes; a description of another writer stays.
        if let Some(description) = &node.description {
            for control in [&control, &self.control] {
                control.update_property(&[gtk4::accessible::Property::Description(description)]);
            }
        } else if self.described.get() {
            for control in [&control, &self.control] {
                control.reset_property(gtk4::AccessibleProperty::Description);
            }
            self.control
                .reset_relation(gtk4::AccessibleRelation::DescribedBy);
        }
        self.described.set(node.description.is_some());
        if let Some(button) = control.downcast_ref::<gtk4::MenuButton>() {
            button.set_label(node.text.as_deref().unwrap_or_default());
            let menu = gtk4::gio::Menu::new();
            for (at, option) in (0u32..).zip(&node.options) {
                let item = gtk4::gio::MenuItem::new(Some(&option.text), None);
                item.set_action_and_target_value(Some("menu.pick"), Some(&at.to_variant()));
                menu.append_item(&item);
            }
            button.set_menu_model(Some(&menu));
        }
        match &node.state {
            NodeState::Checked(on) => {
                if let Some(switch) = control.downcast_ref::<gtk4::Switch>() {
                    switch.set_active(*on);
                } else if let Some(check) = control.downcast_ref::<gtk4::CheckButton>() {
                    check.set_active(*on);
                } else if let Some(toggle) = control.downcast_ref::<gtk4::ToggleButton>() {
                    toggle.set_active(*on);
                } else if let Some(row) = control.downcast_ref::<gtk4::ListBoxRow>() {
                    if *on {
                        row.add_css_class(CURRENT_CLASS);
                    } else {
                        row.remove_css_class(CURRENT_CLASS);
                    }
                    row.update_state(&[gtk4::accessible::State::Selected(Some(*on))]);
                }
            }
            NodeState::Number(number) => {
                let (scale, spin) = if let Some(spin) = control.downcast_ref::<gtk4::SpinButton>() {
                    let scale = spin
                        .prev_sibling()
                        .and_downcast::<gtk4::Scale>()
                        .or_else(|| self.widget.last_child().and_downcast::<gtk4::Scale>());
                    (scale, Some(spin.clone()))
                } else if let Some(scale) = control.first_child().and_downcast::<gtk4::Scale>() {
                    let spin = scale.next_sibling().and_downcast::<gtk4::SpinButton>();
                    (Some(scale), spin)
                } else if let Some(spin) = control
                    .has_css_class("tessera-stepper")
                    .then(|| control.last_child().and_downcast::<gtk4::SpinButton>())
                    .flatten()
                {
                    // A stepper's control is its box, which holds the hidden spin button last.
                    (None, Some(spin))
                } else {
                    (None, None)
                };
                if let Some(spin) = spin {
                    show_number(
                        scale.as_ref().map(|s| s.adjustment()).as_ref(),
                        &spin,
                        number,
                    );
                    // The box of a stepper: also when the number in use did not change, as after
                    // a refused text.
                    if let Some(value_box) = spin
                        .parent()
                        .and_then(|stepper| stepper.first_child())
                        .and_then(|minus| minus.next_sibling())
                        .and_downcast::<gtk4::Entry>()
                        && value_box.text() != number.shown_text()
                    {
                        value_box.set_text(&number.shown_text());
                    }
                    // The slider and the box beside it carry the title of the row: the slider
                    // tells its travel, so a reader tells the two apart.
                    if let Some(scale) = scale {
                        scale.update_property(&[gtk4::accessible::Property::Description(
                            &format!("{}\u{2013}{}", number.low, number.high),
                        )]);
                        if let Some(value) = &node.value_text {
                            scale.update_property(&[gtk4::accessible::Property::ValueText(value)]);
                        }
                    }
                }
            }
            NodeState::Text(text) => {
                if let Some(button) = control.downcast_ref::<gtk4::ColorDialogButton>() {
                    if let Ok(color) = gtk4::gdk::RGBA::parse(text.as_str())
                        && button.rgba() != color
                    {
                        button.set_rgba(&color);
                    }
                // An unchanged text keeps the caret where the user left it.
                } else if let Some(entry) = control.downcast_ref::<gtk4::Entry>()
                    && entry.text() != *text
                {
                    entry.set_text(text);
                }
            }
            NodeState::None => {}
        }
    }

    /// A text the drawn values style (the lines of the HUD card) has no role of the theme's text
    /// scale: its size, weight and colour are the drawn card's. A pill is no heading: its drawn
    /// values style it, and the heading class of its role would make a reader take it for one.
    pub(super) fn restyle_text(&mut self, text: Option<Text>, drawn: bool) {
        let Some(target) = self.text.styled() else {
            return;
        };
        if let Some(old) = self.text_class.take() {
            old.iter().for_each(|class| target.remove_css_class(class));
        }
        if let Some(role) = text.filter(|_| !drawn) {
            let classes = [GnomeHig.text_class(role), GnomeHig.text_size_class(role)];
            classes.iter().for_each(|class| target.add_css_class(class));
            self.text_class = Some(classes);
        }
    }

    pub(super) fn move_to(&self, index: usize) {
        if let Some(parent) = &self.parent {
            parent.relocate(&self.id, index);
        }
    }

    pub(super) fn remove(&mut self) {
        crate::preferences::widgets::hand_focus_on(&self.widget);
        if let Some(parent) = self.parent.take() {
            parent.remove(&self.id);
        }
        self.registry.borrow_mut().remove(&self.id);
        if let Some(window) = self.widget.downcast_ref::<gtk4::Window>() {
            window.destroy();
        }
    }
}
