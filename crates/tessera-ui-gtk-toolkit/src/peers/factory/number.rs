// SPDX-License-Identifier: GPL-3.0-or-later
//! Realizing a number: the spin button, its slider and the unit beside it.

use super::*;
use tessera_ui::toolkit::component::{NodeState, NumberState};
use tessera_ui::toolkit::input::{BoxAct, BoxKey, box_act};

/// The class of a stepper while the reader types in its box.
const TYPING_CLASS: &str = "tessera-stepper-typing";

impl GtkFactory {
    pub(super) fn realize_number(&mut self, node: &ResolvedNode) -> GtkControl {
        if let Some(built) = self.adopted(node) {
            return self.control(node, built);
        }
        let field = gtk4::SpinButton::new(
            Some(&gtk4::Adjustment::new(0.0, 0.0, 0.0, 1.0, 1.0, 0.0)),
            1.0,
            0,
        );
        crate::preferences::widgets::common::hold_input_method_while_realized(&field);
        // Not `set_numeric`: GTK would drop a letter as it is typed, and the reader would never
        // see the text the core refuses with the reason of the control.
        field.set_valign(row_align());
        // As wide as the core says, whatever width the digits of its range could ask for.
        field.set_width_chars(0);
        field.set_width_request(px(self.table.metric(Measure::NumberBoxWidth)));
        // One event for what the reader did to either; the other follows without reporting.
        let quiet = Rc::clone(&self.quiet);
        let send = Rc::new(self.reporter(node));
        // The values are whole numbers in `0..=u32::MAX`, so the cast loses nothing.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let whole = |value: f64| value.round() as u32;
        // A text that is no whole number is no value: the core keeps it as the draft of the row
        // and says why it refuses it. A whole number reaches the core on `value-changed`.
        field.connect_changed({
            let (quiet, send) = (Rc::clone(&quiet), Rc::clone(&send));
            move |field| {
                let text = field.text();
                // GTK writes a text in two steps, and the empty half of it is no input.
                if !quiet.get() && tessera_ui::toolkit::input::numeric::refused_draft(&text) {
                    send(Edit::Text(text.into()));
                }
            }
        });
        // On Enter or focus-out GTK parses the text into a value and writes the value back over
        // it: a refused text would turn into a number and its reason would go. Such a text keeps
        // the value the box holds and stays shown; only the core rewrites it.
        let refused = |field: &gtk4::SpinButton| {
            let text = field.text();
            tessera_ui::toolkit::input::numeric::refused_draft(&text)
        };
        field.connect_input(move |field| refused(field).then(|| Ok(field.value())));
        field.connect_output(move |field| {
            if refused(field) {
                gtk4::glib::Propagation::Stop
            } else {
                gtk4::glib::Propagation::Proceed
            }
        });
        let captionless = self.captionless(node);
        let unit_label = node.unit.as_deref().map(|unit| {
            let label = gtk4::Label::new(Some(unit));
            label.set_wrap(false);
            label.set_valign(gtk4::Align::Center);
            label.add_css_class(SECONDARY_CLASS);
            label
        });
        if node.box_only {
            field.connect_value_changed(move |field| {
                if !quiet.get() {
                    send(Edit::Number(whole(field.value())));
                }
            });
            let control: gtk4::Widget = if let Some(unit_label) = &unit_label {
                let row_box = gtk4::Box::new(
                    gtk4::Orientation::Horizontal,
                    px(self.table.spacing(Spacing::Tight)),
                );
                row_box.append(&field);
                row_box.append(unit_label);
                row_box.upcast()
            } else {
                field.clone().upcast()
            };
            // A row that draws the caption leaves the box with no caption of its own.
            let built = if captionless {
                // A row title can name a number that shares its caption. A separate
                // caption belongs to the spin button, even when a unit wraps the field.
                let shares_title = node
                    .parent
                    .as_ref()
                    .and_then(|parent| self.titles.get(parent))
                    .and_then(WeakRef::upgrade)
                    .is_some_and(|title| Some(title.text().as_str()) == node.text.as_deref());
                let sink = if shares_title {
                    TextSink::Related(control.clone())
                } else {
                    TextSink::Tooltip(field.clone().upcast())
                };
                Built::new(&control, sink).controlled_by(&field)
            } else {
                Built::row(&control).controlled_by(&field)
            };
            return self.control(node, built);
        }
        if node.stepper {
            let minus = gtk4::Button::with_label(
                tessera_ui::toolkit::design_values::DesignValues::STEPPER_MINUS,
            );
            let plus = gtk4::Button::with_label(
                tessera_ui::toolkit::design_values::DesignValues::STEPPER_PLUS,
            );
            minus.add_css_class("tessera-stepper-button");
            plus.add_css_class("tessera-stepper-button");
            // The buttons leave the focus in the box: a click on one is a step from the text in
            // it, not the end of typing.
            minus.set_focus_on_click(false);
            plus.set_focus_on_click(false);
            let value_box = gtk4::Entry::new();
            gtk4::prelude::EntryExt::set_alignment(&value_box, 0.5);
            value_box.set_input_purpose(gtk4::InputPurpose::Digits);
            value_box.add_css_class("tessera-stepper-value");
            crate::preferences::widgets::common::hold_input_method_while_realized(&value_box);
            let stepper_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            stepper_box.set_accessible_role(gtk4::AccessibleRole::SpinButton);
            // The row label already names the stepper through `LabelledBy`.
            stepper_box.add_css_class("linked");
            stepper_box.add_css_class("tessera-stepper");
            if let Some(title) = node
                .parent
                .as_ref()
                .and_then(|parent| self.titles.get(parent))
                .and_then(WeakRef::upgrade)
            {
                field.update_relation(&[gtk4::accessible::Relation::LabelledBy(&[
                    title.upcast_ref()
                ])]);
                minus.update_relation(&[gtk4::accessible::Relation::DescribedBy(&[
                    title.upcast_ref()
                ])]);
                plus.update_relation(&[gtk4::accessible::Relation::DescribedBy(&[
                    title.upcast_ref()
                ])]);
            }
            stepper_box.append(&minus);
            stepper_box.append(&value_box);
            stepper_box.append(&plus);
            if let Some(unit_label) = &unit_label {
                stepper_box.append(unit_label);
            }
            field.set_visible(false);
            stepper_box.append(&field);
            // The hidden spin button holds the number in use and its range; the box shows it
            // (`show_value`) and holds what the reader types.
            let sync_buttons = {
                let (minus, plus, field) = (minus.downgrade(), plus.downgrade(), field.downgrade());
                move |value_box: &gtk4::Entry| {
                    let (Some(minus), Some(plus), Some(field)) =
                        (minus.upgrade(), plus.upgrade(), field.upgrade())
                    else {
                        return;
                    };
                    let range = field.adjustment();
                    let number = NumberState {
                        value: whole(field.value()),
                        low: whole(range.lower()),
                        high: whole(range.upper()),
                        step: whole(range.step_increment()),
                        draft: None,
                    };
                    let (down, up) = number.steps(&value_box.text());
                    let enabled = value_box.is_sensitive();
                    minus.set_sensitive(enabled && down);
                    plus.set_sensitive(enabled && up);
                }
            };
            value_box.connect_changed(sync_buttons.clone());
            value_box.connect_sensitive_notify(sync_buttons.clone());
            // A new range or number under an unchanged text changes the buttons too.
            field.adjustment().connect_changed({
                let (value_box, sync_buttons) = (value_box.downgrade(), sync_buttons.clone());
                move |_| {
                    if let Some(value_box) = value_box.upgrade() {
                        sync_buttons(&value_box);
                    }
                }
            });
            field.connect_value_changed({
                let value_box = value_box.downgrade();
                move |field| {
                    if let Some(value_box) = value_box.upgrade() {
                        value_box.set_text(&field.text());
                        sync_buttons(&value_box);
                    }
                }
            });
            // The core says what each key does in the box; `false` leaves the key to GTK.
            let act = {
                let (field, send) = (field.downgrade(), Rc::clone(&send));
                move |value_box: &gtk4::Entry, key: BoxKey| {
                    let Some(field) = field.upgrade() else {
                        return false;
                    };
                    let text = value_box.text();
                    match box_act(key, text != field.text()) {
                        Some(BoxAct::Keep) => send(Edit::Text(text.into())),
                        Some(BoxAct::Drop) => value_box.set_text(&field.text()),
                        Some(BoxAct::Step(by)) => send(Edit::Step {
                            by,
                            typed: text.into(),
                        }),
                        None => return false,
                    }
                    true
                }
            };
            // Return sends also the number in use: the core then takes an old reason away.
            value_box.connect_activate({
                let act = act.clone();
                move |value_box| {
                    act(value_box, BoxKey::Return);
                }
            });
            // The ring of the box goes around the buttons too (`TYPING_CLASS`).
            let focus = gtk4::EventControllerFocus::new();
            focus.connect_enter({
                let stepper_box = stepper_box.downgrade();
                move |_| {
                    if let Some(stepper_box) = stepper_box.upgrade() {
                        stepper_box.add_css_class(TYPING_CLASS);
                    }
                }
            });
            let (ring, leave) = (stepper_box.downgrade(), act.clone());
            focus.connect_leave(move |focus| {
                if let Some(stepper_box) = ring.upgrade() {
                    stepper_box.remove_css_class(TYPING_CLASS);
                }
                if let Some(value_box) = focus.widget().and_downcast::<gtk4::Entry>() {
                    leave(&value_box, BoxKey::FocusLeft);
                }
            });
            value_box.add_controller(focus);
            let keys = gtk4::EventControllerKey::new();
            // Before the text inside the entry takes the arrows.
            keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
            keys.connect_key_pressed(move |keys, key, _, _| {
                let key = match key {
                    gtk4::gdk::Key::Escape => BoxKey::Escape,
                    gtk4::gdk::Key::Up => BoxKey::Up,
                    gtk4::gdk::Key::Down => BoxKey::Down,
                    _ => return gtk4::glib::Propagation::Proceed,
                };
                match keys.widget().and_downcast::<gtk4::Entry>() {
                    Some(value_box) if act(&value_box, key) => gtk4::glib::Propagation::Stop,
                    _ => gtk4::glib::Propagation::Proceed,
                }
            });
            value_box.add_controller(keys);
            for (button, by) in [(&minus, -1), (&plus, 1)] {
                let (value_box, send) = (value_box.downgrade(), Rc::clone(&send));
                button.connect_clicked(move |_| {
                    if let Some(value_box) = value_box.upgrade() {
                        send(Edit::Step {
                            by,
                            typed: value_box.text().into(),
                        });
                    }
                });
            }
            let built = if captionless {
                let sink = self.tooltip_sink(node, stepper_box.upcast_ref());
                Built::new(&stepper_box, sink).controlled_by(&value_box)
            } else {
                Built::row(&stepper_box).controlled_by(&value_box)
            };
            if let TextSink::Row(label, _) = &built.text {
                for named in [value_box.upcast_ref::<gtk4::Widget>(), field.upcast_ref()] {
                    named.update_relation(&[gtk4::accessible::Relation::LabelledBy(&[
                        label.upcast_ref()
                    ])]);
                }
                minus.update_relation(&[gtk4::accessible::Relation::DescribedBy(&[
                    label.upcast_ref()
                ])]);
                plus.update_relation(&[gtk4::accessible::Relation::DescribedBy(&[
                    label.upcast_ref()
                ])]);
            }
            return self.control(node, built);
        }
        // The knob and the box beside it show one value. The range, the value and the step come
        // from the node (`show_value`); the box takes any number a `u32` holds, so a value typed
        // past the range reaches the tree, which refuses it with the reason of the control.
        let knob = gtk4::Scale::new(
            gtk4::Orientation::Horizontal,
            Some(&gtk4::Adjustment::new(0.0, 0.0, 0.0, 1.0, 1.0, 0.0)),
        );
        knob.set_draw_value(false);
        knob.set_round_digits(0);
        // Beside its box the knob keeps the width of the core; alone on its line it fills it.
        knob.set_hexpand(node.look == Look::KnobLine);
        knob.add_css_class(KNOB_CLASS);
        // The wheel over a slider scrolls the page and never changes the value: the capture
        // phase runs before the scale's own wheel handling, which this one stops.
        let wheel = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::VERTICAL);
        wheel.set_propagation_phase(gtk4::PropagationPhase::Capture);
        wheel.connect_scroll(|wheel, _, dy| {
            if let Some(page) = wheel
                .widget()
                .and_then(|scale| scale.ancestor(gtk4::ScrolledWindow::static_type()))
                .and_then(|page| page.downcast::<gtk4::ScrolledWindow>().ok())
            {
                let adjustment = page.vadjustment();
                adjustment.set_value(tessera_ui::toolkit::input::numeric::scroll_over_slider(
                    adjustment.value(),
                    adjustment.lower(),
                    adjustment.upper(),
                    adjustment.page_size(),
                    dy,
                ));
            }
            gtk4::glib::Propagation::Stop
        });
        knob.add_controller(wheel);
        let knob_line = node.look == Look::KnobLine;
        // The numbers of a knob line stand under it, each at a mark. GTK does not hold the knob
        // there, so a drag goes to the nearest one here.
        if let (true, NodeState::Number(number)) = (knob_line, &node.state) {
            for step in (number.low..=number.high).step_by(number.step.max(1) as usize) {
                knob.add_mark(f64::from(step), gtk4::PositionType::Bottom, None);
            }
            let number = number.clone();
            knob.connect_change_value(move |knob, scroll, asked| {
                if scroll != gtk4::ScrollType::Jump {
                    return gtk4::glib::Propagation::Proceed;
                }
                let step = number.nearest_step(asked.round() as u32);
                knob.adjustment().set_value(f64::from(step));
                gtk4::glib::Propagation::Stop
            });
        }
        knob.set_valign(if knob_line {
            gtk4::Align::Fill
        } else {
            row_align()
        });
        if !knob_line {
            knob.set_width_request(slider_width(&self.table, self.compact.get()));
            self.knobs.borrow_mut().push(knob.downgrade());
        }
        if let Some(id) = node.id.key("row") {
            knob.set_widget_name(&format!("{id}-slider"));
        }
        // The node enables its field; the slider beside it follows.
        field
            .bind_property("sensitive", &knob, "sensitive")
            .sync_create()
            .build();
        let following = Rc::new(Cell::new(false));
        knob.connect_value_changed({
            let (field, following, quiet, send) = (
                field.downgrade(),
                Rc::clone(&following),
                Rc::clone(&quiet),
                Rc::clone(&send),
            );
            move |knob| {
                if quiet.get() || following.replace(true) {
                    return;
                }
                if let Some(field) = field.upgrade() {
                    field.set_value(knob.value());
                }
                send(Edit::Number(whole(knob.value())));
                following.set(false);
            }
        });
        field.connect_value_changed({
            let (knob, following, quiet) = (knob.downgrade(), following, quiet);
            move |field| {
                if quiet.get() || following.replace(true) {
                    return;
                }
                if let Some(knob) = knob.upgrade() {
                    knob.set_value(field.value());
                }
                send(Edit::Number(whole(field.value())));
                following.set(false);
            }
        });
        let built = if knob_line {
            let root = gtk4::Box::new(
                gtk4::Orientation::Vertical,
                px(self.table.spacing(Spacing::Tight)),
            );
            root.add_css_class("tessera-knob-line");
            let top = gtk4::Box::new(gtk4::Orientation::Horizontal, row_gap());
            let title = gtk4::Label::builder()
                .xalign(0.0)
                .hexpand(true)
                .wrap(true)
                .build();
            title.set_mnemonic_widget(Some(&field));
            top.append(&title);
            // `.knob .val`: the value is read-only text beside its unit; the slider sets it.
            let value_label = gtk4::Label::new(Some(&field.text()));
            field.connect_value_changed({
                let value_label = value_label.downgrade();
                move |field| {
                    if let Some(label) = value_label.upgrade() {
                        label.set_text(&field.text());
                    }
                }
            });
            field.set_visible(false);
            let value = gtk4::Box::new(
                gtk4::Orientation::Horizontal,
                tessera_ui::toolkit::design_values::DesignValues::KNOB_UNIT_GAP,
            );
            value.append(&value_label);
            if let Some(unit_label) = &unit_label {
                value.append(unit_label);
            }
            value.append(&field);
            top.append(&value);
            root.append(&top);
            root.append(&knob);
            Built::new(&root, TextSink::Row(title, field.clone().upcast())).controlled_by(&field)
        } else {
            let pair = gtk4::Box::new(
                gtk4::Orientation::Horizontal,
                px(self.table.spacing(Spacing::OptionColumn)),
            );
            pair.append(&knob);
            pair.append(&field);
            if let Some(unit_label) = &unit_label {
                pair.append(unit_label);
            }
            // The native control of the node is the box; the knob is its companion in the row.
            if captionless {
                let sink = self.tooltip_sink(node, pair.upcast_ref());
                Built::new(&pair, sink).controlled_by(&field)
            } else {
                Built::row(&pair).controlled_by(&field)
            }
        };
        // The box is the control a reader types in: the title of the row names it.
        if let TextSink::Row(label, _) = &built.text {
            field.update_relation(&[gtk4::accessible::Relation::LabelledBy(
                &[label.upcast_ref()],
            )]);
            knob.update_relation(&[gtk4::accessible::Relation::LabelledBy(
                &[label.upcast_ref()],
            )]);
        } else if let Some(title) = node
            .parent
            .as_ref()
            .and_then(|parent| self.titles.get(parent))
            .and_then(WeakRef::upgrade)
        {
            knob.update_relation(&[gtk4::accessible::Relation::LabelledBy(
                &[title.upcast_ref()],
            )]);
        }
        self.control(node, built)
    }
}
