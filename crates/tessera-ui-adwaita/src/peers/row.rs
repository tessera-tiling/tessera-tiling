// SPDX-License-Identifier: GPL-3.0-or-later
//! Realizing the row nodes: list rows, radio rows, switches, choices, numbers and entries.

use super::*;

/// Shows the step buttons of a number field, or not, as the core says; the arrow keys step it
/// either way.
fn show_steppers(spin: &gtk4::SpinButton) {
    let mut child = spin.first_child();
    while let Some(widget) = child {
        if widget.is::<gtk4::Button>() {
            widget.set_visible(tessera_ui::toolkit::layout::NUMBER_STEPPERS_VISIBLE);
        }
        child = widget.next_sibling();
    }
}

impl AdwFactory {
    pub(super) fn realize_list_row(&mut self, node: &ResolvedNode) -> AdwControl {
        let link = Rc::new(Link::new(self.adw.clone()));
        self.links.insert(node.id.clone(), Rc::downgrade(&link));
        let gtk = self.gtk.list_row(node);
        // The rule row keeps the height the chrome's stylesheet gives its class.
        if node.look == Look::RuleRow
            && let Some(widget) = self.gtk.native(&node.id)
        {
            widget.add_css_class(RULE_ROW_CLASS);
        }
        if node.look == Look::CycleRow
            && let Some(row) = self.gtk.native(&node.id)
        {
            // GTK CSS has no `:has()`: the list that holds cycle rows carries its own class.
            let mark = |row: &gtk4::Widget| {
                if let Some(list) = row.parent() {
                    list.add_css_class("tessera-cycle-list");
                    if let Some(scroller) = list.ancestor(gtk4::ScrolledWindow::static_type())
                        && scroller.has_css_class("tessera-boxed")
                    {
                        scroller.add_css_class("tessera-cycle-scroller");
                    }
                }
            };
            mark(&row);
            row.connect_parent_notify(mark);
        }
        if node.look == Look::CycleRow
            && let Some(row) = self
                .gtk
                .native(&node.id)
                .and_then(|widget| widget.downcast::<gtk4::ListBoxRow>().ok())
            && let Some(root) = row.child()
            && let Some(line_box) = root.first_child().and_downcast::<gtk4::Box>()
        {
            if let Some(texts) = line_box.first_child() {
                texts.set_visible(false);
                texts.set_hexpand(false);
            }
            if let Some(content) = line_box.last_child().and_downcast::<gtk4::Box>() {
                content.set_orientation(gtk4::Orientation::Horizontal);
                content.set_spacing(tessera_ui_tables::adwaita::Libadwaita::FORM_LINE_SPACING);
                content.set_hexpand(true);
                content.set_halign(gtk4::Align::Fill);
            }
        }
        // A row of a ruled card pads itself (`.row { padding: var(--row-pad) }`), but the library
        // pads only the control slot: the title takes the inline padding too, centred on the
        // line, and the rule above the row (`.row + .row`) is a separator across it.
        if node.look == Look::FormRow
            && let Some(root) = self.gtk.native(&node.id).and_downcast::<gtk4::Box>()
        {
            // The row pads itself with the core's `FormRow` box; the library adds none.
            if let Some(texts) = root.first_child().and_then(|line| line.first_child()) {
                texts.set_valign(gtk4::Align::Center);
                if let Some(title) = texts.first_child() {
                    title.add_css_class("tessera-form-title");
                }
            }
            root.add_css_class("tessera-form-row");
            root.set_spacing(tessera_ui_tables::adwaita::Libadwaita::NO_SPACING);
            root.set_vexpand(false);
        }
        Self::linked(gtk, link, Part::Title, node)
    }

    /// An option radio is an `AdwActionRow`: the radio is its prefix, the label of the option its
    /// title and the help line under it its subtitle (the `Note` the option holds, told through
    /// the link of the option). A radio that is no option of a group stays the plain GTK one.
    pub(super) fn realize_radio(&mut self, node: &ResolvedNode) -> AdwControl {
        let gtk = self.gtk.radio(node);
        let option = node
            .parent
            .clone()
            .filter(|option| option.key("option").is_some());
        let (Some(option), Some(check)) = (option, self.gtk.native(&node.id)) else {
            return gtk.into();
        };
        let row = Self::row(node, "AdwActionRow");
        show(&row, node);
        row.set_property("activatable-widget", &check);
        // The row title names the radio through the activatable link, and the radio keeps
        // its own label text: the radio carries the declared name itself (WCAG 4.1.2),
        // as the spin button of a number row does, and the title names it once.
        let name = node
            .accessible_name
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(node.text.as_deref().unwrap_or_default());
        check.reset_relation(gtk4::AccessibleRelation::LabelledBy);
        check.update_property(&[gtk4::accessible::Property::Label(name)]);
        // The row says the label: the radio draws only its round control.
        if let Some(label) = crate::preferences::widgets::find::<gtk4::Label>(&check) {
            label.set_visible(false);
        }
        let link = Rc::new(Link::new(self.adw.clone()));
        self.links.insert(option, Rc::downgrade(&link));
        *link.row.borrow_mut() = Some(row.downgrade());
        let holder = gtk4::ListBox::builder()
            .selection_mode(gtk4::SelectionMode::None)
            .focusable(false)
            .build();
        holder.append(
            row.downcast_ref::<gtk4::ListBoxRow>()
                .expect("an action row is a list box row"),
        );
        let radio = RadioRow {
            row: row.clone(),
            holder: holder.upcast(),
            check,
            adw: self.adw.clone(),
        };
        radio.adopt();
        Part::Title.tell(&link, node);
        AdwControl {
            gtk,
            row: Some(Row {
                widget: row,
                input: None,
                offset: Rc::default(),
                held: None,
                knob: None,
            }),
            notice: None,
            link: Some((link, Part::Title)),
            suffix: None,
            radio: Some(radio),
        }
    }

    pub(super) fn realize_switch(&mut self, node: &ResolvedNode) -> AdwControl {
        // A switch that is not the control of a row (the header's, a window row's selector)
        // stays the bare switch.
        if !is_row_control(node) {
            return self.gtk.switch(node).into();
        }
        let row = Self::row(node, "AdwSwitchRow");
        show(&row, node);
        let send = self.gtk.reporter(node);
        let held = Held::of(&row, |row| u32::from(row.property::<bool>("active")));
        let input = row.connect_notify_local(Some("active"), {
            let held = Rc::clone(&held);
            move |row: &gtk4::Widget, _| {
                if held.is_new(row) {
                    send(Edit::Toggle(row.property::<bool>("active")));
                }
            }
        });
        self.row_peer(node, row, Some(input), Rc::default(), Some(held))
    }

    pub(super) fn realize_choice(&mut self, node: &ResolvedNode) -> AdwControl {
        // The pop-up of the row of a list is the plain drop-down: libadwaita lets a combo row
        // live only in a `GtkListBox`, and the row of a list is one.
        // The layout box of an area card is a plain drop-down too: a combo row there would
        // stack a title, a value and a chevron into the card's least width, and the card's
        // own select spans the card.
        let in_card = node.parent.as_ref().is_some_and(|parent| {
            matches!(self.gtk.placement_of(parent), Some((NodeKind::Card, _)))
        });
        if in_card
            || !(is_row_control(node) || is_popup_id(&node.id))
            || in_list_row(&self.gtk, node)
        {
            let gtk = self.gtk.choice(node);
            if in_card && let Some(dropdown) = self.gtk.native(&node.id) {
                dropdown.set_hexpand(true);
                dropdown.set_halign(gtk4::Align::Fill);
                dropdown.add_css_class("tessera-card-select");
                if let Some(dropdown) = dropdown.downcast_ref::<gtk4::DropDown>() {
                    one_line_chosen_text(dropdown);
                }
            }
            return gtk.into();
        }
        let row = Self::row(node, "AdwComboRow");
        crate::preferences::widgets::fit_combo_row(&row, Rc::clone(&self.compact));
        self.combos.borrow_mut().push(row.downgrade());
        stack_combo_row(&row, self.compact.get());
        let offset = Rc::new(Cell::new(show(&row, node)));
        // A choice with none chosen shows its title in the value box: the drawn title beside it
        // says the same words twice (the "Move to…" of a window row).
        if node.selected.is_none() {
            hide_drawn_title(&row);
        }
        let send = self.gtk.reporter(node);
        let held = Held::of(&row, |row| row.property::<u32>("selected"));
        let input = row.connect_notify_local(Some("selected"), {
            let offset = Rc::clone(&offset);
            let held = Rc::clone(&held);
            move |row: &gtk4::Widget, _| {
                if !held.is_new(row) {
                    return;
                }
                let at = row.property::<u32>("selected");
                if at != gtk4::INVALID_LIST_POSITION
                    && let Ok(at) = usize::try_from(at)
                    && let Some(option) =
                        tessera_ui::toolkit::realize::ChoiceDisplay::edit(at, offset.get())
                {
                    send(Edit::Choice(option));
                }
            }
        });
        // The combo row takes the place of the row of the tree in the list of rows; where the
        // tree draws no list, the plain drop-down of the tree stands there.
        self.row_peer(node, row, Some(input), offset, Some(held))
    }

    /// The number field that stands in no libadwaita row.
    fn plain_number(&mut self, node: &ResolvedNode) -> AdwControl {
        let control = self.gtk.number(node).into();
        if let Some(spin) = self.gtk.control_of(&node.id).and_downcast() {
            show_steppers(&spin);
        }
        control
    }

    pub(super) fn realize_number(&mut self, node: &ResolvedNode) -> AdwControl {
        if node.value_box_width().is_some() || node.stepper {
            // No libadwaita row takes the place of this row: its title, unit and note stay where
            // the tree puts them, beside and under the plain spin button. A stepper draws its own
            // minus, box and plus there, as on the other systems: `AdwSpinRow` has none.
            if let Some(parent) = node.parent.as_ref() {
                self.links.remove(parent);
            }
            return self.plain_number(node);
        }
        if !is_row_control(node) {
            return self.plain_number(node);
        }
        let row = Self::row(node, "AdwSpinRow");
        row.set_property("adjustment", gtk4::Adjustment::default());
        row.set_property("digits", 0u32);
        row.set_property("numeric", true);
        // `AdwSpinRow` is a presentation, which drops the row and its spin button from the
        // AT-SPI tree; as a list item, like the other rows, both are reached.
        row.set_property("accessible-role", gtk4::AccessibleRole::ListItem);
        if let Some(title_box) = find_widget_where::<gtk4::Box>(&row, &|b| b.has_css_class("title"))
        {
            let min_text =
                i32::try_from(tessera_ui_tables::adwaita::Libadwaita.metric(Measure::MinTextWidth))
                    .unwrap_or(i32::MAX);
            title_box.set_size_request(min_text, -1);
            // The title takes the room the cluster of controls leaves, which sits at the end.
            title_box.set_hexpand(true);
        }
        // The box of a number row is a number field: as wide as the table's
        // number box and one control tall, whatever width its text could ask for.
        if let Some(spin) = crate::preferences::widgets::find::<gtk4::SpinButton>(&row) {
            let table = tessera_ui_tables::adwaita::Libadwaita;
            let px = |name| i32::try_from(table.metric(name)).unwrap_or(i32::MAX);
            spin.set_width_chars(0);
            spin.set_size_request(
                tessera_ui_gtk_toolkit::peers::number_box_px(&table),
                px(Measure::ControlHeight),
            );
            // The filled row gives its suffix room: the box keeps the width of the table.
            spin.set_hexpand(false);
            spin.set_halign(gtk4::Align::End);
            show_steppers(&spin);
        }
        let knob_pair = if node.box_only {
            None
        } else {
            // The slider of the node sits in the row before the box, and is named by the id of the
            // row as the GTK look names it.
            let knob = gtk4::Scale::new(
                gtk4::Orientation::Horizontal,
                Some(&gtk4::Adjustment::default()),
            );
            knob.set_draw_value(false);
            knob.set_round_digits(0);
            knob.set_hexpand(false);
            knob.set_valign(gtk4::Align::Center);
            if let Some(id) = node.id.key("row") {
                knob.set_widget_name(&format!("{id}-slider"));
            }
            let spin = crate::preferences::widgets::find::<gtk4::SpinButton>(&row)
                .and_then(|spin| spin.parent().map(|suffixes| (spin, suffixes)));
            match spin {
                Some((spin, suffixes)) => knob.insert_before(&suffixes, Some(&spin)),
                None => self.adw.add(AddFunction::ActionRowAddSuffix, &row, &knob),
            }
            if let NodeState::Number(number) = &node.state {
                let fit = NumberFit::of(number);
                self.numbers.borrow_mut().push((row.downgrade(), fit));
                fit_number(&row, fit, self.compact.get());
            }
            Some(knob)
        };
        show(&row, node);
        let send = self.gtk.reporter(node);
        let held = Held::of(&row, |row| whole(row.property::<f64>("value")));
        // One event for what the reader does to either; the other follows without reporting.
        let following = Rc::new(Cell::new(false));
        let input = row.connect_notify_local(Some("value"), {
            let (held, following, knob) = (
                Rc::clone(&held),
                Rc::clone(&following),
                knob_pair.as_ref().map(glib::object::ObjectExt::downgrade),
            );
            move |row: &gtk4::Widget, _| {
                if held.is_new(row) {
                    send(Edit::Number(whole(row.property::<f64>("value"))));
                }
                if let Some(knob) = knob.as_ref().and_then(glib::WeakRef::upgrade)
                    && !following.replace(true)
                {
                    knob.set_value(row.property::<f64>("value"));
                    following.set(false);
                }
            }
        });
        let knob_state = knob_pair.map(|knob| {
            let moved = knob.connect_value_changed({
                let row = row.downgrade();
                move |knob| {
                    if following.replace(true) {
                        return;
                    }
                    if let Some(row) = row.upgrade() {
                        row.set_property("value", knob.value());
                    }
                    following.set(false);
                }
            });
            (knob, moved)
        });
        let mut control = self.row_peer(node, row, Some(input), Rc::default(), Some(held));
        if let (Some(row), Some(knob_state)) = (&mut control.row, knob_state) {
            row.knob = Some(knob_state);
        }
        control
    }

    pub(super) fn realize_entry(&mut self, node: &ResolvedNode) -> AdwControl {
        let row = Self::row(node, "AdwEntryRow");
        show(&row, node);
        let send = self.gtk.reporter(node);
        let held = row.downgrade();
        let input = row.connect_local("entry-activated", false, move |_| {
            if let Some(row) = held.upgrade()
                && let Some(edit) = tessera_ui::toolkit::input::numeric::entry_text(true, || {
                    row.property::<String>("text")
                })
            {
                send(edit);
            }
            None
        });
        self.row_peer(node, row, Some(input), Rc::default(), None)
    }
}

impl AdwFactory {
    /// The peer of `node` over `row`, which already shows the node: `input` is the handler
    /// that reports what the user does with the row, held quiet while the tree writes to it.
    ///
    /// A libadwaita row draws only inside a `GtkListBox`. Where it does not take the place of
    /// the row of a list ([`Self::take_place`]), it gets a list of its own to sit in.
    pub(super) fn row_peer(
        &mut self,
        node: &ResolvedNode,
        row: gtk4::Widget,
        input: Option<glib::SignalHandlerId>,
        offset: Rc<Cell<usize>>,
        held: Option<Rc<Held>>,
    ) -> AdwControl {
        let link = self.take_place(node, &row);
        let in_list_box = link.is_none() && !self.parent_lists_rows(node);
        let gtk = if in_list_box && let Ok(in_list) = row.clone().downcast::<gtk4::ListBoxRow>() {
            self.gtk.adopted_control_in_list(node, &in_list)
        } else {
            // A row the parent lists is a row of that list; a row that replaced a `ListRow`
            // sits where the `ListRow` was.
            self.gtk.adopted_control(node, &row, link.is_none())
        };
        // An action row beside its note keeps its own width; every other row fills the card.
        if !(is_row_control(node)
            && node.text.is_some()
            && node.symbol != Some(Symbol::Disclosure)
            && row.type_().name() == "AdwActionRow")
        {
            fill_card(&row);
        }
        if in_list_box {
            mark_row_card(&row);
        }
        let link = link.or_else(|| {
            if !in_list_box || !is_row_control(node) {
                return None;
            }
            let parent = node.parent.as_ref()?;
            let link = self.links.get(parent)?.upgrade()?;
            if let Some(list_row) = self.gtk.native(parent) {
                hide_row_chrome(&list_row, &link);
            }
            if let Some(holder) = row.parent() {
                holder.set_hexpand(true);
            }
            *link.row.borrow_mut() = Some(row.downgrade());
            link.describe(node);
            link.show();
            self.carried_subtitle(&link, &row);
            Some(link)
        });
        AdwControl {
            gtk,
            row: Some(Row {
                widget: row,
                input,
                offset,
                held,
                knob: None,
            }),
            notice: None,
            link: link.map(|link| (link, Part::Row)),
            suffix: None,
            radio: None,
        }
    }

    /// Whether the parent of `node` holds its children as the rows of a list: the core declared
    /// it a list, or a group it framed.
    pub(super) fn parent_lists_rows(&self, node: &ResolvedNode) -> bool {
        node.parent
            .as_ref()
            .is_some_and(|parent| self.rows_of.contains(parent))
    }

    /// The peer of `node` over its GTK peer, which tells its text to the row of `link`.
    pub(super) fn linked(
        gtk: GtkControl,
        link: Rc<Link>,
        part: Part,
        node: &ResolvedNode,
    ) -> AdwControl {
        part.tell(&link, node);
        AdwControl {
            gtk,
            row: None,
            notice: None,
            link: Some((link, part)),
            suffix: None,
            radio: None,
        }
    }

    /// The link of the `ListRow` that holds the control `node`, once the libadwaita row `row`
    /// has taken its place in the list of rows: the row shows the title and the subtitle the
    /// link carries. `None` where the row of the tree sits in no list of rows: a libadwaita
    /// row belongs to a `GtkListBox`, and the plain GTK row of the tree stands there instead.
    pub(super) fn take_place(
        &mut self,
        node: &ResolvedNode,
        row: &gtk4::Widget,
    ) -> Option<Rc<Link>> {
        if !is_row_control(node) {
            return None;
        }
        let parent = node.parent.as_ref()?;
        let link = self.links.get(parent)?.upgrade()?;
        if !self.gtk.replace_row(parent, row) {
            return None;
        }
        // The list row resolves to the row that stands in its place in the list.
        self.gtk.rehome(parent, row);
        *link.row.borrow_mut() = Some(row.downgrade());
        link.describe(node);
        link.show();
        self.carried_subtitle(&link, row);
        Some(link)
    }

    /// The row carries the link's subtitle itself and [`Link::speak`] says it, so the plain note
    /// the row replaced needs no relation to the row.
    pub(super) fn carried_subtitle(&mut self, link: &Rc<Link>, row: &gtk4::Widget) {
        if row.find_property("subtitle").is_none() {
            // The row before this one may have carried the note, which now shows by itself.
            if let Some((note, widget)) = link.plain_note() {
                self.gtk.rehome(&note, &widget);
            }
            return;
        }
        let notes = std::mem::take(&mut *link.subtitle_notes.borrow_mut());
        if notes.is_empty() {
            return;
        }
        self.gtk.carry_notes(&notes);
        // A carried note is the subtitle the row shows.
        if let Some(label) = super::layout::find_widget_where::<gtk4::Label>(row, &|label| {
            label.has_css_class("subtitle")
        }) {
            for note in &notes {
                self.gtk.rehome(note, &label);
            }
        }
    }
}
