// SPDX-License-Identifier: GPL-3.0-or-later
//! Realizing the controls: switches, choices, radios, entries, colours, buttons, menu buttons, links, field buttons, text fields and chips.

use super::*;

impl GtkFactory {
    pub(super) fn realize_switch(&mut self, node: &ResolvedNode) -> GtkControl {
        if let Some(built) = self.adopted(node) {
            return self.control(node, built);
        }
        if node.look == Look::CaptionedCheckbox {
            // A check box with its text beside it.
            let check = gtk4::CheckButton::new();
            check.set_valign(gtk4::Align::Center);
            let send = self.reporter(node);
            check.connect_toggled(move |check| send(Edit::Toggle(check.is_active())));
            return self.control(node, Built::new(&check, TextSink::Check(check.clone())));
        }
        // A check box whose text is only the name a reader hears: the box alone, as the selection
        // of a window row.
        if node.look == Look::Checkbox {
            let check = gtk4::CheckButton::new();
            check.set_valign(gtk4::Align::Center);
            // The box alone is the whole target: keep it at the size of an icon button.
            check.set_size_request(ICON_BUTTON_SIDE, ICON_BUTTON_SIDE);
            let send = self.reporter(node);
            check.connect_toggled(move |check| send(Edit::Toggle(check.is_active())));
            let name = TextSink::Name(check.clone().upcast::<gtk4::Widget>());
            return self.control(node, Built::new(&check, name));
        }
        let switch = gtk4::Switch::new();
        let send = self.reporter(node);
        switch.connect_active_notify(move |switch| send(Edit::Toggle(switch.is_active())));
        // The switch of a window header has no title beside it: its text is its name and its
        // tooltip, and it sits in the bar as it is. A switch under a group or a fold keeps
        // its title beside it.
        let in_header = node
            .parent
            .as_ref()
            .is_some_and(|parent| matches!(self.placed.get(parent), Some((NodeKind::Header, _))));
        // A switch that shows no text has no caption to put beside it: an empty, expanding
        // label would make its row taller than the buttons it stands with.
        let built = if in_header || node.text.is_none() || self.captionless(node) {
            switch.set_valign(gtk4::Align::Center);
            let sink = self.tooltip_sink(node, switch.upcast_ref());
            Built::new(&switch, sink)
        } else {
            Built::row(&switch)
        };
        self.control(node, built)
    }

    pub(super) fn realize_choice(&mut self, node: &ResolvedNode) -> GtkControl {
        if let Some(built) = self.adopted(node) {
            return self.control(node, built);
        }
        // A pop-up with nothing chosen shows the words of its node in its own frame: a caption
        // beside it would say them twice (the "Move to…" of a window row and of the selection
        // bar).
        let captionless = self.captionless(node) || node.selected.is_none();
        // Only a value beside its caption keeps the legible floor: a captionless pop-up sits in
        // a card whose least width is `AreaCardMinWidth`, which 12 characters would outgrow.
        let min_chars = if captionless {
            -1
        } else {
            tessera_ui::toolkit::layout::VALUE_TEXT_MIN_CHARS
        };
        let dropdown = choice_dropdown(&[], min_chars);
        if !captionless {
            value_column(&dropdown);
        } else if node.selected.is_none() {
            // The select of the prototype is as wide as its widest destination ("Move to…" of a
            // window row, 130 px at 1120): the pop-up keeps that floor whatever the first label.
            dropdown.set_size_request(MOVE_TO_CHOOSER_MIN_WIDTH, -1);
        }
        let send = self.reporter(node);
        let placeholder = Rc::new(Cell::new(0));
        dropdown.connect_selected_notify({
            let placeholder = Rc::clone(&placeholder);
            move |dropdown| {
                let at = dropdown.selected();
                if at != gtk4::INVALID_LIST_POSITION
                    && let Ok(at) = usize::try_from(at)
                    && let Some(at) = at.checked_sub(placeholder.get())
                {
                    send(Edit::Choice(at));
                }
            }
        });
        let mut built = if captionless {
            dropdown.set_valign(gtk4::Align::Center);
            let sink = self.tooltip_sink(node, dropdown.upcast_ref());
            Built::new(&dropdown, sink)
        } else {
            Built::row(&dropdown)
        };
        built.placeholder = Some(placeholder);
        self.control(node, built)
    }

    pub(super) fn realize_radio(&mut self, node: &ResolvedNode) -> GtkControl {
        let radio = gtk4::CheckButton::new();
        let group_key = node
            .parent
            .as_ref()
            .and_then(|parent| {
                if parent.key("option").is_some() {
                    self.placed.get(parent).and_then(|(_, gp)| gp.clone())
                } else {
                    Some(parent.clone())
                }
            })
            .unwrap_or_else(|| node.id.clone());
        let leader = self.radios.entry(group_key).or_default();
        radio.set_group(Some(leader));
        // A row of radios is anchored on the group of its options, the node that carries the
        // anchor; the radio of an option takes no name, and the search hands the focus over
        // to the first of them ([`name_anchor`]).
        if let Some(group) = node
            .parent
            .as_ref()
            .filter(|option| option.key("option").is_some())
            .and_then(|option| self.placed.get(option))
            .and_then(|(_, group)| group.as_ref())
            && let Some(row) = node.id.key("row")
            && let Some(control) = self.controls.get(group)
        {
            control.set_widget_name(row);
        }
        let send = self.reporter(node);
        radio.connect_toggled(move |radio| {
            if radio.is_active() {
                send(Edit::Toggle(true));
            }
        });
        let built = Built::new(&radio, TextSink::Check(radio.clone()));
        // An item of a wrapping line stands alone: only a radio that is itself an option of a
        // column holds its lines under it, where their host insets them.
        let in_line = self
            .parent_host(node)
            .is_some_and(|host| matches!(host.slots, Slots::Wrap(_)));
        if in_line || node.id.name() != Some("option") {
            return self.control(node, built);
        }
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let lines = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        root.append(&radio);
        root.append(&lines);
        let mut built = built.hosting(Slots::Flow(lines), None);
        built.root = root.upcast();
        self.control(node, built)
    }

    pub(super) fn realize_entry(&mut self, node: &ResolvedNode) -> GtkControl {
        if let Some(built) = self.adopted(node) {
            return self.control(node, built);
        }
        let entry = gtk4::Entry::new();
        crate::preferences::widgets::common::hold_input_method_while_realized(&entry);
        value_column(&entry);
        let send = Rc::new(self.reporter(node));
        // Each edit goes to the tree as it is made: the core decides what it means and when.
        report_text_changes(&entry, {
            let send = Rc::clone(&send);
            move |edit| send(edit)
        });
        entry.connect_activate(move |entry| send(Edit::Text(entry.text().into())));
        let built = if self.captionless(node) {
            entry.set_valign(gtk4::Align::Center);
            let sink = self.tooltip_sink(node, entry.upcast_ref());
            Built::new(&entry, sink)
        } else {
            Built::row(&entry)
        };
        self.control(node, built)
    }

    /// The toolkit's colour picker: a button that shows the colour and opens GTK's colour dialog.
    pub(super) fn realize_color(&mut self, node: &ResolvedNode) -> GtkControl {
        if let Some(built) = self.adopted(node) {
            return self.control(node, built);
        }
        let dialog = gtk4::ColorDialog::builder().with_alpha(false).build();
        let button = gtk4::ColorDialogButton::new(Some(dialog));
        value_column(&button);
        let send = self.reporter(node);
        button.connect_rgba_notify(move |button| {
            let rgba = button.rgba();
            let byte = |channel: f32| (channel * 255.0).round().clamp(0.0, 255.0) as u8;
            send(Edit::Text(tessera_ui::accent::to_hex([
                byte(rgba.red()),
                byte(rgba.green()),
                byte(rgba.blue()),
            ])));
        });
        let built = if self.captionless(node) {
            button.set_valign(gtk4::Align::Center);
            let sink = self.tooltip_sink(node, button.upcast_ref());
            Built::new(&button, sink)
        } else {
            Built::row(&button)
        };
        self.control(node, built)
    }

    pub(super) fn realize_button(&mut self, node: &ResolvedNode) -> GtkControl {
        let built = match self.adopted(node) {
            Some(built) => built,
            None => self.pressable(node, false),
        };
        // The window frame of a dialog draws its close button; the node the core keeps for it
        // only answers Escape.
        let closes_dialog = node.parent.as_ref().is_some_and(|parent| {
            node.id == parent.child(tessera_ui::preferences::pages::dialogs::CLOSE_KEY)
                && matches!(self.placed.get(parent), Some((NodeKind::Dialog, _)))
        });
        if closes_dialog {
            built.root.set_visible(false);
        }
        self.control(node, built)
    }

    pub(super) fn realize_menu_button(&mut self, node: &ResolvedNode) -> GtkControl {
        // The menu is filled where the options are shown; each item names the option it picks.
        let button = gtk4::MenuButton::new();
        button.set_always_show_arrow(true);
        let send = self.reporter(node);
        let pick = gtk4::gio::SimpleAction::new("pick", Some(gtk4::glib::VariantTy::UINT32));
        pick.connect_activate(move |_, at| {
            if let Some(at) = at.and_then(gtk4::glib::Variant::get::<u32>)
                && let Ok(at) = usize::try_from(at)
            {
                send(Edit::Choice(at));
            }
        });
        let actions = gtk4::gio::SimpleActionGroup::new();
        actions.add_action(&pick);
        button.insert_action_group("menu", Some(&actions));
        let built = Built::new(&button, TextSink::Name(button.clone().upcast()));
        self.control(node, built)
    }

    pub(super) fn realize_link(&mut self, node: &ResolvedNode) -> GtkControl {
        let built = self.pressable(node, true);
        self.control(node, built)
    }

    pub(super) fn realize_field_button(&mut self, node: &ResolvedNode) -> GtkControl {
        let built = self.pressable(node, false);
        self.control(node, built)
    }

    pub(super) fn realize_text_field(&mut self, node: &ResolvedNode) -> GtkControl {
        let entry = gtk4::Entry::new();
        crate::preferences::widgets::common::hold_input_method_while_realized(&entry);
        report_text_changes(&entry, self.reporter(node));
        // The text of a field is its example: the placeholder, and the name unless the node
        // names itself.
        let built = Built::new(&entry, TextSink::Entry(entry.clone()));
        self.control(node, built)
    }

    pub(super) fn realize_chip(&mut self, node: &ResolvedNode) -> GtkControl {
        if let Look::Tag(_) = node.look
            && let Some(class) = pill_class(node.look)
        {
            // The tag of a fact (the About environment) is read, never pressed.
            let label = gtk4::Label::builder()
                .selectable(node.selectable)
                .halign(gtk4::Align::Start)
                .build();
            label.add_css_class(class);
            return self.control(node, Built::new(&label, TextSink::Label(label.clone())));
        }
        let built = chip();
        if node.id.key("level").is_some() {
            built.root.add_css_class("permission-level");
        }
        if let Some(class) = pill_class(node.look) {
            built.root.remove_css_class(CHIP_CLASS);
            built.root.add_css_class(class);
        }
        if let TextSink::Toggle(chip) = &built.text {
            if let Some(name) = &node.accessible_name {
                chip.set_tooltip_text(Some(name));
            }
            let send = self.reporter(node);
            let guard = self.guard(node);
            chip.connect_clicked(move |chip| {
                // GTK toggles before reporting a press. Restore the last
                // checked state until the tree changes it, even when no filter is selected.
                let previous = !chip.is_active();
                if guard.is_shown(&Edit::Toggle(previous)) {
                    chip.set_active(previous);
                }
                send(Edit::Press);
            });
        }
        // A monitor of the map is drawn at the size the core gives it (`.mon-node`).
        // shortcut: the size is set when the chip is made; a monitor resized while the page is
        // open keeps its old box until the page is built again.
        if let Some(monitor) =
            node.parent
                .as_ref()
                .and_then(|parent| self.topologies.get(parent))
                .and_then(|topology| {
                    topology.monitors.iter().find(|monitor| {
                        node.id.key("monitor") == Some(monitor.id.to_string().as_str())
                    })
                })
        {
            let (width, height) = monitor.node_size();
            built.root.set_size_request(width as i32, height as i32);
        }
        self.control(node, built)
    }
}

/// Reports the text of `entry` each time it changes. GTK also says the entry changed when its
/// text did not (letting the input method go on unrealize does): that is no edit, and reporting
/// it from inside a teardown rebuilt the page around widgets being destroyed.
fn report_text_changes(entry: &gtk4::Entry, send: impl Fn(Edit) + 'static) {
    let last = std::cell::RefCell::new(entry.text());
    entry.connect_changed(move |entry| {
        let text = entry.text();
        if last.replace(text.clone()) != text {
            send(Edit::Text(text.into()));
        }
    });
}
