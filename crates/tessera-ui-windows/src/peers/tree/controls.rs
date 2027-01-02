// SPDX-License-Identifier: GPL-3.0-or-later
//! Interactive controls: buttons, chips, menus, option pickers and the shortcut recorder.

use super::*;

impl Painter<'_, '_> {
    // Rows may draw controls directly, bypassing node(). Wrap each editor
    // here so a slider beside a NumberBox still delegates Ctrl+Z to the window.
    pub(super) fn editor(&self, field: View) -> Border {
        Border::new()
            .content(field)
            .on_got_focus(self.context.callback(|_| Message::FieldFocus(true)))
            .on_lost_focus(self.context.callback(|_| Message::FieldFocus(false)))
    }

    pub(super) fn control(&self, node: &TreeNode) -> View {
        let id = node.id.clone();
        match node.kind {
            NodeKind::Switch => {
                let toggle =
                    ToggleSwitch::new()
                        .is_on(matches!(node.state, NodeState::Checked(true)))
                        .is_enabled(node.enabled)
                        // WinUI keeps 154 px for the "On"/"Off" text, which leaves the switch
                        // away from the end of its row.
                        .min_width(0.0)
                        // The row names the switch: no "On"/"Off" beside it.
                        .on_content(TextBlock::new().text(""))
                        .off_content(TextBlock::new().text(""))
                        .on_toggled(self.context.callback(move |on: bool| {
                            Message::Control(id.clone(), Edit::Toggle(on))
                        }));
                // The switch the core moves the focus to (a search hit) takes it.
                let toggle = match &self.focus_button {
                    Some((target, reference)) if *target == node.id => {
                        toggle.element_ref(*reference)
                    }
                    _ => toggle,
                };
                // The name the core gives the switch, so assistive technology finds it by
                // its own label rather than by the row that holds it.
                let toggle = toggle.automation_help_text(self.help(node));
                let name = self.spoken(node);
                if name.is_empty() {
                    toggle.into()
                } else {
                    toggle.automation_name(name).into()
                }
            }
            // With nothing chosen the box shows the node's text ("Move to…") and a reader hears
            // the node's own name; without them it is an empty box.
            // The narrow section picker is a drop-down button: WinUI's ComboBox paints the
            // chosen item white on the accent fill (2.31:1 dark) and the binding offers no
            // brush or resource setter for it, while a menu item keeps the neutral theme text.
            NodeKind::Choice if tessera_ui::toolkit::realize::winui_menu_choice(&node.id) => {
                let shown = node
                    .selected
                    .and_then(|index| node.options.get(index))
                    .map_or_else(
                        || self.text(node),
                        |option| option.text.resolve(self.localizer),
                    );
                self.menu_with_text(node, shown)
            }
            NodeKind::Choice => {
                let combo = ComboBox::new()
                    .horizontal_alignment(HorizontalAlignment::Stretch)
                    .items_source(self.options(node))
                    .placeholder_text(self.text(node))
                    .automation_name(self.spoken(node))
                    .automation_help_text(self.help(node))
                    .selected_index(node.selected)
                    .is_enabled(node.enabled)
                    .on_selection_changed(self.context.callback(move |index: Option<usize>| {
                        Message::Control(id.clone(), Edit::Choice(index.unwrap_or_default()))
                    }));
                let combo = if self.child_hint(node).keeps_widest {
                    combo
                } else {
                    combo.width(f64::from(self.part_width(node)))
                };
                match &self.focus_button {
                    Some((target, reference)) if *target == node.id => {
                        combo.element_ref(*reference).into()
                    }
                    _ => combo.into(),
                }
            }
            // The toolkit's colour picker: the colour the core states, and a pick goes back as the
            // text `#rrggbb`. The row shows a swatch of the core's width at its end; pressing it
            // opens the picker in a flyout, so the inline picker never squeezes the row's title.
            NodeKind::Color => {
                let [red, green, blue] = swatch_rgb(&node.state, accent);
                // The swatch is one text line high, the height of the button's own label.
                let swatch = Border::new()
                    .background(Color::rgb(red, green, blue))
                    .content(TextBlock::new().text(" "));
                let picker = ColorPicker::new()
                    .color(Color::rgb(red, green, blue))
                    .is_alpha_enabled(false)
                    .is_enabled(node.enabled)
                    .automation_name(self.spoken(node))
                    .automation_help_text(self.help(node))
                    .on_color_changed(self.context.callback(move |color: Color| {
                        Message::Control(
                            id.clone(),
                            Edit::Text(tessera_ui::accent::to_hex([color.r, color.g, color.b])),
                        )
                    }));
                let mut button = Button::new()
                    .is_enabled(node.enabled)
                    .automation_name(self.spoken(node))
                    .automation_help_text(self.help(node))
                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                    .content(swatch);
                // The core's width is the one of the whole control, with the padding of the button.
                if let SizeRule::Metric(measure) = self.child_hint(node).size {
                    button = button.width(f64::from(self.table.metric(measure)));
                }
                // The flyout makes a view of the button, which takes no reference any more.
                let button = match &self.focus_button {
                    Some((target, reference)) if *target == node.id => {
                        button.element_ref(*reference)
                    }
                    _ => button,
                };
                button.flyout_with(Flyout::rich(picker).placement(FlyoutPlacement::Bottom))
            }
            NodeKind::Number => {
                let NodeState::Number(number) = &node.state else {
                    return self.note(node);
                };
                if node.stepper {
                    return self.stepper(node, number);
                }
                let slider = |id: NodeId| {
                    // `windows-reactor` gives a slider no text for its value: the help carries it.
                    let value = node.value_text.as_ref().map(|text| self.resolve(text));
                    let help: Vec<_> = value
                        .into_iter()
                        .chain([self.help(node)])
                        .filter(|text| !text.is_empty())
                        .collect();
                    Slider::new()
                        .minimum(f64::from(number.low))
                        .maximum(f64::from(number.high))
                        .step_frequency(f64::from(number.step))
                        .value(f64::from(number.knob_value()))
                        .is_enabled(node.enabled)
                        .automation_name(self.spoken(node))
                        .automation_help_text(help.join(". "))
                        .on_value_changed(self.context.callback(move |value: f64| {
                            Message::Control(id.clone(), Edit::Number(value.round() as u32))
                        }))
                };
                let number_box = NumberBox::new()
                    .width(f64::from(tessera_ui::toolkit::layout::number_box_width(
                        self.table.metric(Measure::NumberBoxWidth),
                        text_scale(),
                    )))
                    .minimum(f64::from(number.low))
                    .maximum(f64::from(number.high))
                    .value(f64::from(number.value))
                    .is_enabled(node.enabled)
                    .automation_name(self.spoken(node))
                    .automation_help_text(self.help(node))
                    .on_value_changed({
                        let id = id.clone();
                        self.context.callback(move |value: Option<f64>| {
                            Message::Control(
                                id.clone(),
                                Edit::Number(value.unwrap_or_default() as u32),
                            )
                        })
                    });
                let target_is_self = matches!(
                    &self.focus_button,
                    Some((target, _)) if *target == node.id
                );
                let number_box = if node.box_only
                    && let Some((_, reference)) = self
                        .focus_button
                        .as_ref()
                        .filter(|(target, _)| *target == node.id)
                {
                    self.editor(number_box.element_ref(*reference).into())
                } else {
                    self.editor(number_box.into())
                };
                let unit = || {
                    node.unit.as_ref().map(|unit| {
                        KeyedView::new(
                            "unit",
                            TextBlock::new()
                                .text(unit.resolve(self.localizer))
                                .vertical_alignment(VerticalAlignment::Center),
                        )
                    })
                };
                // A box alone has no knob; every other number is a knob and its box side by side
                // (the prototype's `.knob` and GTK's pair).
                if node.box_only {
                    return number_box.into();
                }
                // `.knob-line`: the value stands as text above the row's slider, which fills the
                // row; the number box and the unit are not drawn beside it.
                if matches!(node.look, Look::KnobLine) {
                    let s = slider(id).horizontal_alignment(HorizontalAlignment::Stretch);
                    return match &self.focus_button {
                        Some((target, reference)) if *target == node.id => {
                            s.element_ref(*reference).into()
                        }
                        _ => s.into(),
                    };
                }
                let width = if self.compact {
                    Measure::SliderNarrowWidth
                } else {
                    Measure::SliderPreferredWidth
                };
                let s = slider(id).width(f64::from(self.table.metric(width)));
                let s: View = if target_is_self && let Some((_, reference)) = &self.focus_button {
                    s.element_ref(*reference).into()
                } else {
                    s.into()
                };
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(self.gap(node))
                    .keyed_children(
                        [
                            KeyedView::new("slider", s),
                            KeyedView::new(
                                "box",
                                number_box.vertical_alignment(VerticalAlignment::Center),
                            ),
                        ]
                        .into_iter()
                        .chain(unit()),
                    )
                    .into()
            }
            _ => {
                let text = match &node.state {
                    NodeState::Text(text) => text.clone(),
                    _ => String::new(),
                };
                let mut field = TextBox::new()
                    .resource_overrides(focus_underline())
                    .text(text)
                    .automation_name(self.spoken(node))
                    .automation_help_text(self.help(node))
                    .is_enabled(node.enabled)
                    .on_text_changed(self.context.callback(move |text: Rc<str>| {
                        Message::Control(id.clone(), Edit::Text(text.to_string()))
                    }));
                // A box of a named width keeps it at the start of its cell, not the row's width.
                let hint = self.child_hint(node);
                if let SizeRule::Metric(measure) = hint.size
                    && hint.span != Span::Full
                {
                    field = field
                        .width(f64::from(self.table.metric(measure)))
                        .horizontal_alignment(HorizontalAlignment::Left);
                }
                // The field the core returns the focus to (a refused key) takes it.
                let field = match &self.focus_button {
                    Some((target, reference)) if *target == node.id => {
                        field.element_ref(*reference).into()
                    }
                    _ => field.into(),
                };
                self.editor(field).into()
            }
        }
    }

    pub(super) fn options(&self, node: &TreeNode) -> Vec<String> {
        node.options
            .iter()
            .map(|option| option.text.resolve(self.localizer))
            .collect()
    }

    pub(super) fn toggle_button(
        &self,
        node: &TreeNode,
        checked: bool,
        automation_id: NodeId,
    ) -> windows_reactor::ToggleButton {
        let id = node.id.clone();
        let button = windows_reactor::ToggleButton::new()
            .is_checked(checked)
            .is_enabled(node.enabled)
            .automation_id(automation_id.to_string())
            .automation_name(self.spoken(node))
            .automation_help_text(self.help(node))
            .on_is_checked_changed(
                self.context
                    .callback(move |_: Option<bool>| Message::Control(id.clone(), Edit::Press)),
            );
        match &self.focus_button {
            Some((target, reference)) if *target == node.id => button.element_ref(*reference),
            _ => button,
        }
    }

    /// A button with no text of its own draws its symbol's glyph and carries its name; with
    /// neither the button is an empty box.
    pub(super) fn button(&self, node: &TreeNode) -> View {
        let icon = self.symbol(node);
        let icon_only = node.text.is_none() && icon.is_some();
        if let Some(active) =
            super::super::toggle_state(node.kind, self.segmented.get(), &node.state)
        {
            let button = self.toggle_button(
                node,
                active,
                if self.expose_ids {
                    node.id.child("toggle")
                } else {
                    node.id.clone()
                },
            );
            return match icon {
                Some(image) => button.content(image).into(),
                None => button
                    .content(TextBlock::new().text(self.text(node)))
                    .into(),
            };
        }
        let button = Button::new()
            .style(button_style(node.prominent, icon_only, node.look))
            .is_enabled(node.enabled)
            .on_click(self.unit(&node.id, Edit::Press))
            .automation_name(self.spoken(node))
            .automation_help_text(self.help(node));
        // The ink below is chosen against the accent in force, so the fill paints that accent.
        let primary = (node.prominent && !icon_only).then(|| primary_pair(node.enabled));
        let drawn = DrawnValues::for_design(Design::Windows);
        let radius = tessera_ui::toolkit::component::chip_radius(
            node.kind,
            self.segmented.get(),
            drawn.chip.radius,
            self.table.control_size(ControlSize::Regular),
        );
        let flush =
            node.look == Look::Borderless && container_hints(node, self.compact, &drawn).flush;
        // The style reads its padding once: an override on the button does not reach it.
        let button = if flush {
            button.margin(Thickness::xy(
                -f64::from(DrawnValues::WINDOWS_BUTTON_INSET),
                0.0,
            ))
        } else {
            button
        };
        let button = if primary.is_some() || radius.is_some() {
            let (button, resources) = if let Some((fill, _)) = primary {
                (button.background(fill), primary_resources())
            } else {
                (button, ResourceOverrides::new())
            };
            let resources = match radius {
                Some(value) => resources.set("ControlCornerRadius", CornerRadius::from(value)),
                None => resources,
            };
            button.resource_overrides(resources)
        } else {
            button
        };
        let button = match &self.focus_button {
            Some((target, reference)) if *target == node.id => button.element_ref(*reference),
            _ => button,
        };
        let mut text = labels::row_text(self.text(node));
        if let Some((_, ink)) = primary {
            text = text.foreground(ink);
        }
        let content: View = match (icon, node.text.is_some()) {
            (Some(image), true) => StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(f64::from(drawn.button_gap))
                .keyed_children([
                    KeyedView::new("symbol", image),
                    KeyedView::new("text", text),
                ])
                .into(),
            (Some(image), false) => image.into(),
            (None, _) => text.into(),
        };
        button.content(content).into()
    }

    /// The tool control with its description under it.
    pub(super) fn described_chip(&self, chip: &TreeNode, note: &TreeNode) -> View {
        StackPanel::new()
            .orientation(Orientation::Vertical)
            .spacing(self.gap(chip))
            .keyed_children([
                KeyedView::new("tool", self.button(chip)),
                KeyedView::new(
                    "description",
                    TextBlock::new()
                        .text(self.text(note))
                        .text_wrapping(TextWrapping::Wrap),
                ),
            ])
            .into()
    }

    /// A drop-down button: its text, and the flyout of its actions. A pick goes back as the
    /// same `Edit::Choice` the options of a pop-up send.
    pub(super) fn menu(&self, node: &TreeNode) -> View {
        self.menu_with_text(node, self.text(node))
    }

    pub(super) fn menu_with_text(&self, node: &TreeNode, text: String) -> View {
        let items = node
            .options
            .iter()
            .map(|option| MenuItem::item(option.key.as_str(), option.text.resolve(self.localizer)));
        let keys: Vec<Key> = node
            .options
            .iter()
            .map(|option| Key::from(option.key.as_str()))
            .collect();
        let id = node.id.clone();
        // A key no item carries picks past the last option, which the core rejects.
        let picked = self.context.callback(move |key: Key| {
            let index = keys
                .iter()
                .position(|candidate| *candidate == key)
                .unwrap_or(keys.len());
            Message::Control(id.clone(), Edit::Choice(index))
        });
        let button = DropDownButton::new()
            .horizontal_alignment(cross_horizontal(
                Align::Start,
                self.child_hint(node).form_span,
            ))
            .is_enabled(node.enabled)
            .automation_name(self.spoken(node))
            .automation_help_text(self.help(node))
            .content(TextBlock::new().text(text));
        // The menu makes a view of the button, which takes no reference any more.
        let button = match &self.focus_button {
            Some((target, reference)) if *target == node.id => button.element_ref(*reference),
            _ => button,
        };
        button.menu(Menu::new(items, picked))
    }

    /// The recorder is a button that shows the combination it holds, a key cap per key joined by
    /// "+", or its prompt while it listens.
    pub(super) fn recorder(&self, node: &TreeNode) -> View {
        // A WinUI button has no value for a reader: the core puts the keys in the help.
        let (name, help) = self.resolved.get(&node.id).map_or_else(
            || (self.spoken(node), self.help(node)),
            |node| {
                let read = node.reader_text(false);
                (read.name, read.description.unwrap_or_default())
            },
        );
        let button = Button::new()
            .is_enabled(node.enabled)
            // The core starts recording from `Toggle(true)` on the recorder (the focus gesture of
            // other toolkits) or from its Change button; a press carries neither.
            .on_click(self.unit(
                &node.id,
                tessera_ui::toolkit::event::routing::button_edit(node.kind),
            ))
            .automation_name(name)
            .automation_help_text(help);
        let button = match &self.focus_button {
            Some((target, reference)) if *target == node.id => button.element_ref(*reference),
            _ => button,
        };
        let keys = recorder_keys(node, self.localizer);
        if keys.is_empty() {
            return button
                .content(TextBlock::new().text(recorder_caption(node, self.localizer)))
                .into();
        }
        let keycap = DrawnValues::DEFAULT.keycap;
        let caps = keys.into_iter().enumerate().flat_map(|(index, key)| {
            let join = (index > 0).then(|| {
                KeyedView::new(
                    format!("join-{index}"),
                    TextBlock::new()
                        .text(tessera_ui::preferences::KEY_JOIN)
                        .vertical_alignment(VerticalAlignment::Center),
                )
            });
            join.into_iter().chain([KeyedView::new(
                format!("key-{index}"),
                Border::new()
                    .padding(Thickness::xy(
                        f64::from(keycap.shape.padding_inline),
                        f64::from(keycap.shape.padding_block),
                    ))
                    .corner_radius(f64::from(keycap.shape.radius))
                    .border_thickness(Thickness::uniform(f64::from(keycap.shape.border_width)))
                    .border_brush(card_stroke())
                    .background(cap_face(keycap))
                    .content(super::labels::key_label(key)),
            )])
        });
        button
            .content(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(f64::from(keycap.gap))
                    .keyed_children(caps),
            )
            .into()
    }
}
