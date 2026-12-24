// SPDX-License-Identifier: GPL-3.0-or-later
//! Realizing a number: the spin button, its slider and the unit beside it.

use super::*;
use tessera_ui::toolkit::component::NodeState;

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
                if !quiet.get() && !text.is_empty() && text.parse::<u32>().is_err() {
                    send(Edit::Text(text.into()));
                }
            }
        });
        // On Enter or focus-out GTK parses the text into a value and writes the value back over
        // it: a refused text would turn into a number and its reason would go. Such a text keeps
        // the value the box holds and stays shown; only the core rewrites it.
        let refused = |field: &gtk4::SpinButton| {
            let text = field.text();
            !text.is_empty() && text.parse::<u32>().is_err()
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
            // A box the core gives a width (the resize step) keeps it.
            if let Some(width) = node.value_box_width() {
                field.set_width_request(px(self.table.metric(width)));
            }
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
            let minus = gtk4::Button::with_label("\u{2212}");
            let plus = gtk4::Button::with_label("+");
            minus.add_css_class("tessera-stepper-button");
            plus.add_css_class("tessera-stepper-button");
            let value_label = gtk4::Label::new(Some(&field.text()));
            value_label.set_wrap(false);
            value_label.add_css_class("tessera-stepper-value");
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
                minus.update_relation(&[gtk4::accessible::Relation::DescribedBy(&[
                    title.upcast_ref()
                ])]);
                plus.update_relation(&[gtk4::accessible::Relation::DescribedBy(&[
                    title.upcast_ref()
                ])]);
            }
            stepper_box.append(&minus);
            stepper_box.append(&value_label);
            stepper_box.append(&plus);
            if let Some(unit_label) = &unit_label {
                stepper_box.append(unit_label);
            }
            field.set_visible(false);
            stepper_box.append(&field);
            let sync_buttons = {
                let (minus, plus, value_label) =
                    (minus.downgrade(), plus.downgrade(), value_label.downgrade());
                move |field: &gtk4::SpinButton| {
                    let adj = field.adjustment();
                    let val = field.value();
                    let enabled = field.is_sensitive();
                    if let Some(m) = minus.upgrade() {
                        m.set_sensitive(enabled && val > adj.lower());
                    }
                    if let Some(p) = plus.upgrade() {
                        p.set_sensitive(enabled && val < adj.upper());
                    }
                    if let Some(lbl) = value_label.upgrade() {
                        lbl.set_text(&field.text());
                    }
                }
            };
            field.connect_value_changed({
                let (quiet, send, sync_buttons) =
                    (Rc::clone(&quiet), Rc::clone(&send), sync_buttons.clone());
                move |field| {
                    sync_buttons(field);
                    if !quiet.get() {
                        send(Edit::Number(whole(field.value())));
                    }
                }
            });
            field.connect_sensitive_notify(move |field| sync_buttons(field));
            minus.connect_clicked({
                let field = field.downgrade();
                move |_| {
                    if let Some(field) = field.upgrade() {
                        field.spin(gtk4::SpinType::StepBackward, 1.0);
                    }
                }
            });
            plus.connect_clicked({
                let field = field.downgrade();
                move |_| {
                    if let Some(field) = field.upgrade() {
                        field.spin(gtk4::SpinType::StepForward, 1.0);
                    }
                }
            });
            let built = if captionless {
                let sink = self.tooltip_sink(node, stepper_box.upcast_ref());
                Built::new(&stepper_box, sink).controlled_by(&field)
            } else {
                Built::row(&stepper_box).controlled_by(&field)
            };
            if let TextSink::Row(label, _) = &built.text {
                field.update_relation(&[gtk4::accessible::Relation::LabelledBy(&[
                    label.upcast_ref()
                ])]);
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
        knob.set_hexpand(true);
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
                let target = adjustment.value() + dy * adjustment.page_size().powf(2.0 / 3.0);
                let top = (adjustment.upper() - adjustment.page_size()).max(adjustment.lower());
                adjustment.set_value(target.clamp(adjustment.lower(), top));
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
            let value = gtk4::Box::new(gtk4::Orientation::Horizontal, 3);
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
