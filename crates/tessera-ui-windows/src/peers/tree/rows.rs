// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows a page lists: settings rows, windows, radios, checkboxes, filters and the layout cycle.

use super::*;

impl Painter<'_, '_> {
    /// D6: a window of the Areas list. Wide, what the row says and what it offers share one
    /// line; narrow, the offers stand on a second line, indented under the names. A bare check
    /// box keeps no least width, so the icon stays beside it, and the controls are the bare
    /// pop-up and button, not rows that repeat their title.
    pub(super) fn window_row(&self, node: &TreeNode) -> View {
        // The indent of the second line: check box, gap and icon of the first (D6).
        let second_line_indent = f64::from(Win32Translation.spacing(Spacing::CompactIndent));
        let part = |suffix: &str| {
            node.children
                .iter()
                .find(|c| c.id.to_string().ends_with(suffix))
        };
        let (Some(says), Some(controls)) = (part("/says"), part("/controls")) else {
            return StackPanel::new().keyed_children(self.children(node)).into();
        };
        let columns = says
            .children
            .iter()
            .map(|child| match self.child_hint(child).size {
                SizeRule::Fill => GridLength::Star(1.0),
                _ => GridLength::Auto,
            });
        let cells: Vec<KeyedView> = says
            .children
            .iter()
            .enumerate()
            .map(|(column, child)| {
                let view = match child.kind {
                    NodeKind::Switch => self.named(
                        child,
                        CheckBox::new()
                            .min_width(0.0)
                            .is_checked(matches!(child.state, NodeState::Checked(true)))
                            .is_enabled(child.enabled)
                            .automation_name(self.spoken(child))
                            .automation_help_text(self.help(child))
                            .on_is_checked_changed({
                                let id = child.id.clone();
                                self.context.callback(move |on: Option<bool>| {
                                    Message::Control(
                                        id.clone(),
                                        Edit::Toggle(on.unwrap_or_default()),
                                    )
                                })
                            })
                            .into(),
                    ),
                    _ => self.member(child, &says.children),
                };
                KeyedView::new(
                    child.id.to_string(),
                    Border::new()
                        .grid_column(column as i32)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(view),
                )
            })
            .collect();
        let gap = self.gap(says);
        let said = Grid::new()
            .columns(columns)
            .column_spacing(gap)
            .keyed_children(cells);
        let offers = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(self.gap(controls))
            .keyed_children(controls.children.iter().map(|child| {
                KeyedView::new(child.id.to_string(), self.named(child, self.part(child)))
            }));
        if self.compact {
            return StackPanel::new()
                .spacing(self.gap(node))
                .keyed_children([
                    KeyedView::new("says", said),
                    KeyedView::new(
                        "controls",
                        Border::new()
                            .margin(Thickness::new(second_line_indent, 0.0, 0.0, 0.0))
                            .content(offers),
                    ),
                ])
                .into();
        }
        Grid::new()
            .columns([GridLength::Star(1.0), GridLength::Auto])
            .column_spacing(self.gap(node))
            .keyed_children([
                KeyedView::new("says", Border::new().grid_column(0).content(said)),
                KeyedView::new(
                    "controls",
                    Border::new()
                        .grid_column(1)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(offers),
                ),
            ])
            .into()
    }

    pub(super) fn checkbox(&self, node: &TreeNode) -> View {
        let id = node.id.clone();
        let name = self.spoken(node);
        let boxed = CheckBox::new()
            .is_checked(matches!(node.state, NodeState::Checked(true)))
            .is_enabled(node.enabled)
            .on_is_checked_changed(self.context.callback(move |on: Option<bool>| {
                Message::Control(id.clone(), Edit::Toggle(on.unwrap_or_default()))
            }))
            .automation_name(name)
            .automation_help_text(self.help(node));
        if matches!(node.look, Look::CaptionedCheckbox) {
            boxed.content(TextBlock::new().text(self.text(node))).into()
        } else {
            boxed.into()
        }
    }

    /// One option of a column of radios. The core emits a node per option, so each is a
    /// `RadioButton`: the options of a row share its `GroupName` (the row key of the id) and
    /// checking one sends `Toggle(true)` for a card or `Press` for a level. The
    /// lines under the option stand below it, in line with its label.
    pub(super) fn radio(&self, node: &TreeNode, checked: bool) -> View {
        let id = node.id.clone();
        let edit = if node.kind == NodeKind::Chip {
            Edit::Press
        } else {
            Edit::Toggle(true)
        };
        let label: View = if node.kind == NodeKind::Chip {
            crate::preferences::WinUiThemePalette::level_label(self.text(node), checked).into()
        } else {
            TextBlock::new().text(self.text(node)).into()
        };
        let button = RadioButton::new()
            .group_name(node.id.key("row").unwrap_or_default())
            .is_checked(checked)
            .is_enabled(node.enabled)
            .automation_name(self.spoken(node))
            .automation_help_text(self.help(node))
            .content(label)
            .on_checked(
                self.context
                    .callback(move |_: Option<bool>| Message::Control(id.clone(), edit.clone())),
            );
        let button = match &self.focus_button {
            Some((target, reference)) if *target == node.id => button.element_ref(*reference),
            _ => button,
        };
        if node.children.is_empty() {
            return button.into();
        }
        let inset = f64::from(self.table.metric(Measure::RadioTitleInset));
        let lines = node.children.iter().map(|child| {
            KeyedView::new(
                child.id.to_string(),
                Border::new()
                    .margin(Thickness::new(inset, 0.0, 0.0, 0.0))
                    .content(self.node(child)),
            )
        });
        StackPanel::new()
            .keyed_children(std::iter::once(KeyedView::new("radio", button)).chain(lines))
            .into()
    }

    /// A text field that shows its text as the example, the name a reader hears kept apart.
    pub(super) fn filter(&self, node: &TreeNode) -> View {
        let id = node.id.clone();
        let text = match &node.state {
            NodeState::Text(text) => text.clone(),
            _ => String::new(),
        };
        let name = self.spoken(node);
        // A field the core keeps at least a width (the key in a row) never shrinks to its text.
        let at_least = match self.child_hint(node).size.along(Axis::Horizontal) {
            SizeRule::AtLeast(measure) => f64::from(self.table.metric(measure)),
            _ => 0.0,
        };
        let field = TextBox::new()
            .resource_overrides(focus_underline())
            .text(text)
            .placeholder_text(self.text(node))
            .is_enabled(node.enabled)
            .min_width(self.min_width(node).max(at_least))
            .automation_name(name)
            .automation_help_text(self.help(node))
            .on_text_changed(self.context.callback(move |text: Rc<str>| {
                Message::Control(id.clone(), Edit::Text(text.to_string()))
            }));
        // The field the core returns the focus to (a refused key) takes it.
        if let Some((target, reference)) = &self.focus_button
            && *target == node.id
        {
            return self.editor(field.element_ref(*reference).into()).into();
        }
        let field = match &self.focus {
            Some((target, reference)) if *target == node.id => field.element_ref(*reference).into(),
            _ => field.into(),
        };
        self.editor(field).into()
    }

    /// A row of a settings page: the label at the start and the control at the end.
    pub(super) fn row(&self, node: &TreeNode) -> View {
        if node.kind == NodeKind::Number && !matches!(node.state, NodeState::Number(_)) {
            return self.note(node);
        }
        let control = self.control(node);
        let _ = self.send(&node.id, Edit::Press);
        // `.knob-line`: the title with the value and unit at the end of its line, and the
        // knob alone on the line below, across the row.
        if let (Look::KnobLine, NodeState::Number(number)) = (&node.look, &node.state) {
            let value = match &node.unit {
                Some(unit) => format!("{} {}", number.shown_text(), unit.resolve(self.localizer)),
                None => number.shown_text(),
            };
            let head = Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .column_spacing(self.gap(node))
                .keyed_children([
                    KeyedView::new(
                        "label",
                        Border::new()
                            .grid_column(0)
                            .content(self.label_column(node)),
                    ),
                    KeyedView::new("value", TextBlock::new().grid_column(1).text(value)),
                ]);
            return StackPanel::new()
                .spacing(self.gap(node))
                .keyed_children([
                    KeyedView::new("head", head),
                    KeyedView::new("control", control),
                ])
                .into();
        }
        Grid::new()
            .columns([GridLength::Star(1.0), GridLength::Auto])
            .column_spacing(self.gap(node))
            .keyed_children([
                KeyedView::new(
                    "label",
                    Border::new()
                        .vertical_alignment(VerticalAlignment::Center)
                        .grid_column(0)
                        .content(self.label_column(node)),
                ),
                KeyedView::new(
                    "control",
                    Border::new()
                        .horizontal_alignment(HorizontalAlignment::Right)
                        .grid_column(1)
                        .content(control),
                ),
            ])
            .into()
    }

    /// Draw the compact matrix as a card with one layout selector per declared cell.
    pub(super) fn compact_matrix_row(&self, node: &TreeNode) -> View {
        let drawn = DrawnValues::for_design(Design::Windows);
        let metrics = drawn.layouts;
        let lines = node
            .children
            .iter()
            .filter(|line| shown(line, true))
            .map(|line| {
                let parts: Vec<_> = line
                    .children
                    .iter()
                    .filter(|part| shown(part, true))
                    .collect();
                let columns = parts.iter().map(|part| match part.kind {
                    NodeKind::Choice => GridLength::Star(1.0),
                    _ => GridLength::Auto,
                });
                let cells = parts.iter().enumerate().map(|(column, part)| {
                    KeyedView::new(
                        part.id.to_string(),
                        Border::new()
                            .grid_column(column as i32)
                            .vertical_alignment(VerticalAlignment::Center)
                            .content(self.part(part)),
                    )
                });
                KeyedView::new(
                    line.id.to_string(),
                    Grid::new()
                        .columns(columns)
                        .column_spacing(f64::from(metrics.matrix_column_gap))
                        .keyed_children(cells),
                )
            });
        let inline = f64::from(metrics.matrix_row_padding_inline);
        let block = f64::from(metrics.matrix_row_padding_block);
        self.card_frame(Border::new())
            .padding(Thickness::new(inline, block, inline, block))
            .content(StackPanel::new().spacing(self.gap(node)).keyed_children(
                std::iter::once(KeyedView::new("label", self.label_column(node))).chain(lines),
            ))
            .into()
    }

    /// Title and description in one column, the control at the end of the line.
    pub(super) fn list_row(&self, node: &TreeNode) -> View {
        let parts: Vec<&TreeNode> = node
            .children
            .iter()
            .filter(|child| {
                shown(child, self.compact) && !describes_row(&node.id, &child.id, child.kind)
            })
            .collect();
        let texts = self.label_column(node);
        if parts.is_empty() {
            return texts;
        }
        let drawn = DrawnValues::for_design(Design::Windows);
        let hints = container_hints(node, self.compact, &drawn);
        if hints.axis == Axis::Vertical {
            // Under the title a lone control takes the width the core gives it: a pop-up or a
            // number spans the row, anything else starts at the row's start.
            let span = match parts.as_slice() {
                [only] => self.child_hint(only).form_span,
                _ => Span::Content,
            };
            return StackPanel::new()
                .spacing(self.gap(node))
                .keyed_children([
                    KeyedView::new("label", texts),
                    KeyedView::new(
                        "control",
                        Border::new()
                            .horizontal_alignment(cross_horizontal(Align::Start, span))
                            .content(self.row_end(&parts)),
                    ),
                ])
                .into();
        }
        // `LayoutSpec::before_title`: the picture of the row leads it.
        let (before, after): (Vec<&TreeNode>, Vec<&TreeNode>) = parts
            .into_iter()
            .partition(|part| self.child_hint(part).before_title);
        let side = |parts: &[&TreeNode]| {
            Border::new()
                .horizontal_alignment(HorizontalAlignment::Right)
                // Without this a number box or a tag grows to the height of the row.
                .vertical_alignment(cross_vertical(hints.align, Span::Content))
                .content(self.row_end(parts))
        };
        let mut columns = Vec::new();
        let mut cells = Vec::new();
        if !before.is_empty() {
            columns.push(GridLength::Auto);
            cells.push(KeyedView::new("lead", side(&before)));
        }
        // Stretched to the height of the control, a text of one line would stand at the top.
        let label = Border::new()
            .vertical_alignment(cross_vertical(hints.align, Span::Content))
            .grid_column(columns.len() as i32);
        columns.push(GridLength::Star(1.0));
        cells.push(KeyedView::new("label", label.content(texts)));
        if !after.is_empty() {
            let control = side(&after).grid_column(columns.len() as i32);
            columns.push(GridLength::Auto);
            cells.push(KeyedView::new("control", control));
        }
        Grid::new()
            .columns(columns)
            .column_spacing(self.gap(node))
            .keyed_children(cells)
            .into()
    }

    /// The title, and under it the lines that describe the row, the row-description gap apart.
    pub(super) fn label_column(&self, node: &TreeNode) -> View {
        let title = self.styled_text(node).min_width(self.min_width(node));
        let lines: Vec<&TreeNode> = node
            .children
            .iter()
            .filter(|child| describes_row(&node.id, &child.id, child.kind))
            .collect();
        if lines.is_empty() {
            return title.into();
        }
        let mut children = vec![KeyedView::new("title", title)];
        for line in lines {
            children.push(KeyedView::new(line.id.to_string(), self.node(line)));
        }
        row_description_column(children, row_description_gap(&self.table)).into()
    }

    pub(super) fn row_end(&self, parts: &[&TreeNode]) -> View {
        if let [only] = parts {
            return self.part(only);
        }
        control_cluster(
            &self.table,
            parts
                .iter()
                .map(|child| {
                    // A number box beside a switch keeps its own height (`.ctl { align-items: center }`).
                    let part = Border::new()
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(self.part(child));
                    KeyedView::new(child.id.to_string(), part)
                })
                .collect(),
        )
        .into()
    }

    /// A control at the end of a titled row: the row already shows the title, so the control
    /// does not repeat it.
    pub(super) fn part(&self, child: &TreeNode) -> View {
        if let Some(view) = self.standalone(child) {
            return view;
        }
        match child.kind {
            NodeKind::Switch
            | NodeKind::Choice
            | NodeKind::Entry
            | NodeKind::TextField
            | NodeKind::Number
            | NodeKind::Color => self.control(child),
            _ => self.node(child),
        }
    }

    /// A check box and a filter field stand alone: the row around them would repeat their
    /// own text as a title, and a row that ends in one draws it the same way.
    pub(super) fn standalone(&self, node: &TreeNode) -> Option<View> {
        if let Some(checked) = exclusive_choice(node, self.levels.get()) {
            return Some(self.radio(node, checked));
        }
        match (node.kind, &node.look) {
            (NodeKind::Switch, Look::Checkbox | Look::CaptionedCheckbox) => {
                Some(self.checkbox(node))
            }
            (NodeKind::TextField, _) => Some(self.filter(node)),
            // `.area-card select { width: 100% }`: the layout pop-up of an area card stands
            // alone under the caption, its name spoken but never drawn beside it.
            (NodeKind::Choice, _) if self.in_area_card.get() => Some(self.control(node)),
            // The narrow section picker sits under its own caption node: no row title beside it.
            (NodeKind::Choice, _)
                if node.id == tessera_ui::preferences::pages::nav::selector_id() =>
            {
                Some(self.control(node))
            }
            _ => None,
        }
    }

    /// The name a reader hears: the node's own, or its text; empty for decorative nodes.
    pub(super) fn spoken(&self, node: &TreeNode) -> String {
        if node.decorative {
            return String::new();
        }
        node.accessible_name
            .as_ref()
            .or(node.text.as_ref())
            .map(|text| text.resolve(self.localizer))
            .unwrap_or_default()
    }

    /// What a reader hears after the name of a control: its unit, the notes that explain it and
    /// why it is off. Empty takes away what an earlier paint said.
    pub(super) fn help(&self, node: &TreeNode) -> String {
        described_in(self.root, node, self.localizer).unwrap_or_default()
    }

    /// A row of the cycle: number, picture and name on one line over a divider, the layout
    /// shown filled with a tint of the text colour; a press picks it.
    pub(super) fn cycle_row(&self, node: &TreeNode) -> View {
        let values = DrawnValues::for_design(Design::Windows).layouts;
        let inline = f64::from(values.row_padding_inline);
        let block = f64::from(values.row_padding_block);
        let id = node.id.clone();
        let row = Border::new()
            .padding(Thickness::new(inline, block, inline, block))
            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
            .border_brush(ThemeBrush::CardStroke)
            .on_pointer_released(
                self.context
                    .callback(move |_: PointerEventInfo| Message::Control(id.clone(), Edit::Press)),
            )
            .content(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(f64::from(values.row_gap))
                    .keyed_children(node.children.iter().map(|child| {
                        KeyedView::new(
                            child.id.to_string(),
                            Border::new()
                                .vertical_alignment(VerticalAlignment::Center)
                                .content(self.node(child)),
                        )
                    })),
            );
        match picked_fill(node) {
            Some(fill) => row.background(fill).into(),
            None => row.into(),
        }
    }

    /// The row that adds a layout: a plus and the text in the accent colour, under a divider.
    pub(super) fn add_row(&self, node: &TreeNode) -> View {
        let values = DrawnValues::for_design(Design::Windows).layouts;
        let mut parts = Vec::new();
        if let Some(glyph) = glyph(node.symbol) {
            parts.push(KeyedView::new(
                "icon",
                FontIcon::new()
                    .glyph(glyph)
                    .foreground(ThemeBrush::AccentText),
            ));
        }
        parts.push(KeyedView::new(
            "text",
            TextBlock::new()
                .text(self.text(node))
                .font_weight(weight(values.add_text_weight))
                .foreground(ThemeBrush::AccentText),
        ));
        let button = Button::new()
            .style(ButtonStyle::Subtle)
            .is_enabled(node.enabled)
            .on_click(self.unit(&node.id, Edit::Press))
            .automation_name(self.spoken(node))
            .automation_help_text(self.help(node))
            .resource_overrides(ResourceOverrides::new().set(
                "ButtonPadding",
                Thickness::new(
                    f64::from(values.add_padding_inline),
                    f64::from(values.add_padding_block),
                    f64::from(values.add_padding_inline),
                    f64::from(values.add_padding_block),
                ),
            ))
            .content(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(f64::from(values.add_gap))
                    .keyed_children(parts),
            );
        let button: View = match &self.focus_button {
            Some((target, reference)) if *target == node.id => {
                button.element_ref(*reference).into()
            }
            _ => button.into(),
        };
        Border::new()
            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
            .border_brush(ThemeBrush::CardStroke)
            .content(button)
            .into()
    }
}

impl crate::preferences::WinUiThemePalette {
    /// Resolve a role using the same contrast settings as the rest of the window.
    #[doc(hidden)]
    pub fn brush(color: Role) -> Color {
        role(color)
    }

    /// The native radio retains the focus, selection and automation behaviour.
    #[doc(hidden)]
    pub fn level_label(text: String, checked: bool) -> Border {
        let (track, fill, ink) = DrawnValues::for_design(Design::Windows).levels();
        Border::new()
            .background(Self::brush(if checked { fill } else { track }))
            .content(
                TextBlock::new()
                    .text(text)
                    .foreground(Self::brush(if checked { ink } else { Role::Text })),
            )
    }
}
