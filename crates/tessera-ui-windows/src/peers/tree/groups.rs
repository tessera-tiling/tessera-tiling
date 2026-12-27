// SPDX-License-Identifier: GPL-3.0-or-later
//! Groups of rows: their header, footer, frame and card.

use super::*;

impl Painter<'_, '_> {
    pub(super) fn group(&self, node: &TreeNode) -> View {
        // A topology selector is the canvas. Painting the chips as a
        // row as well would be a second set of monitor tabs.
        if let Some(selector) = paint::monitor_paint(node) {
            return self.monitor_selector(node, &selector);
        }
        let drawn = DrawnValues::for_design(Design::Windows);
        let hints = container_hints(node, self.compact, &drawn);
        if frames_rows(node, self.in_card.get(), hints.axis) {
            return self.framed_group(node);
        }
        let axis = hints.axis;
        let show_title = node.text.is_some()
            && (matches!(node.kind, NodeKind::Page)
                || matches!(node.look, Look::Headed | Look::FormHeading)
                || node.kind == NodeKind::Group
                    && (node.heading.is_some()
                        || node
                            .children
                            .iter()
                            .any(|child| child.kind == NodeKind::Radio)));
        let orientation = match axis {
            Axis::Horizontal
                if !(show_title && hints.grid.is_some())
                    && !paint::is_lone_part(node, axis, self.compact) =>
            {
                Orientation::Horizontal
            }
            _ => Orientation::Vertical,
        };
        let mut views = Vec::new();
        if show_title {
            let title = if matches!(node.kind, NodeKind::Page) {
                self.page_title(node)
            } else {
                self.group_heading(node)
            };
            views.push(KeyedView::new("heading", title));
        } else if paint::is_titled_row(node) {
            // The title of the row at the weight the row declares; its children trail it.
            let title = self.heading_text(
                node,
                Win32Translation::FONT_PIXELS,
                self.child_hint(node).weight,
            );
            views.push(KeyedView::new("heading", title));
        }
        // The title of a row takes what its trailing parts leave, and wraps or ends in an ellipsis
        // there: a stack would let it run past the end of the line.
        if !views.is_empty()
            && axis == Axis::Horizontal
            && hints.trail
            && (node.kind == NodeKind::ListRow || self.child_hint(node).lines.is_some())
        {
            let gap = self.gap(node);
            let trail = StackPanel::new()
                .orientation(Orientation::Horizontal)
                .spacing(gap)
                .keyed_children(self.aligned_children(node, axis, hints.align));
            views.push(KeyedView::new(
                "trail",
                Border::new().grid_column(1).content(trail),
            ));
            return Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .column_spacing(gap)
                .keyed_children(views)
                .into();
        }
        match self.container_hint(node).grid {
            // `repeat(auto-fit, minmax(min, 1fr))` in the compact form: the cards wrap to the
            // width the window has instead of standing in one clipped strip.
            // shortcut: two star columns, what the 430 px compact window fits at the card's 170 px
            // least width; upgrade to a width-driven count when the compact form widens.
            Some((_, u32::MAX)) if self.compact && node.children.len() > 1 => {
                let gap = self.gap(node);
                let drawn = DrawnValues::for_design(Design::Windows);
                // The compact window's content width: its narrowest width less the page sides.
                let room = f64::from(
                    WindowSpec::PREFERENCES
                        .tight_width()
                        .saturating_sub(2 * drawn.page_padding_compact),
                );
                let kids: Vec<&TreeNode> = node
                    .children
                    .iter()
                    .filter(|child| {
                        shown(child, self.compact)
                            && !paint::is_consumed_description(child, &node.children)
                    })
                    .collect();
                for (line, pair) in kids.chunks(2).enumerate() {
                    let cells: Vec<KeyedView> = pair
                        .iter()
                        .enumerate()
                        .map(|(column, child)| {
                            KeyedView::new(
                                child.id.to_string(),
                                Border::new()
                                    .grid_column(column as i32)
                                    .content(self.member(child, &node.children)),
                            )
                        })
                        .collect();
                    views.push(KeyedView::new(
                        format!("line-{line}"),
                        Grid::new()
                            .max_width(room)
                            .horizontal_alignment(HorizontalAlignment::Left)
                            .columns([GridLength::Star(1.0), GridLength::Star(1.0)])
                            .column_spacing(gap)
                            .keyed_children(cells),
                    ));
                }
            }
            Some((_, columns)) if columns > 1 && node.children.len() > 1 => {
                let lines = node.children.chunks(columns as usize).enumerate();
                for (line, chunk) in lines {
                    let cells: Vec<KeyedView> = chunk
                        .iter()
                        .filter(|child| {
                            shown(child, self.compact)
                                && !paint::is_consumed_description(child, &node.children)
                        })
                        .map(|child| {
                            KeyedView::new(child.id.to_string(), self.member(child, &node.children))
                        })
                        .collect();
                    views.push(KeyedView::new(
                        format!("line-{line}"),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(self.gap(node))
                            .keyed_children(cells),
                    ));
                }
            }
            _ if hints.wrap && axis == Axis::Horizontal => {
                // Use core wrap policy; measured text widths remain provider-specific.
                let kids: Vec<&TreeNode> = node
                    .children
                    .iter()
                    .filter(|child| {
                        shown(child, self.compact)
                            && !paint::is_consumed_description(child, &node.children)
                    })
                    .collect();
                let gap = self.table.spacing(hints.gap.unwrap_or(Spacing::Tight));
                let compact_wrap = self.compact && self.child_hint(node).compact == Compact::Wrap;
                let available = if compact_wrap {
                    WindowSpec::PREFERENCES
                        .narrow_width()
                        .saturating_sub(2 * drawn.page_padding_compact)
                } else {
                    self.room.get()
                };
                let room = available.saturating_sub(
                    2 * self
                        .table
                        .spacing(self.container_hint(node).pad_name.unwrap_or(Spacing::Tight)),
                );
                let widths: Vec<u32> = kids
                    .iter()
                    .map(|child| match self.child_hint(child).size {
                        // A field that fills or spans the compact wrapping line asks for the whole line.
                        SizeRule::Fill => self.part_width(child),
                        _ if compact_wrap && self.child_hint(child).own_line => room,
                        _ => self.part_width(child),
                    })
                    .collect();
                let lines = flow_lines_with_breaks(
                    &widths,
                    room,
                    |_| gap,
                    |index| self.child_hint(kids[index]).keeps_with_previous,
                    |index| self.child_hint(kids[index]).can_break_before,
                );
                for (line, run) in lines.into_iter().enumerate() {
                    // A text alone on its line wraps in it; a stack would let it run past the end.
                    if let [only] = &kids[run.clone()]
                        && (matches!(self.child_hint(only).size, SizeRule::Fill)
                            || matches!(
                                only.kind,
                                NodeKind::Info
                                    | NodeKind::Note
                                    | NodeKind::Button
                                    | NodeKind::Group
                            ))
                    {
                        views.push(KeyedView::new(
                            format!("line-{line}"),
                            self.member(only, &node.children),
                        ));
                        continue;
                    }
                    let run = &kids[run];
                    // A field shares its line with the pick list in equal columns (`.app-line`).
                    if run.iter().any(|child| child.kind == NodeKind::TextField) {
                        let columns = run.iter().map(|child| match child.kind {
                            NodeKind::TextField | NodeKind::Choice => GridLength::Star(1.0),
                            _ => GridLength::Auto,
                        });
                        let cells: Vec<KeyedView> = run
                            .iter()
                            .enumerate()
                            .map(|(column, child)| {
                                let view = if child.kind == NodeKind::Choice {
                                    self.control(child)
                                } else {
                                    self.member(child, &node.children)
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
                        views.push(KeyedView::new(
                            format!("line-{line}"),
                            Grid::new()
                                .columns(columns)
                                .column_spacing(f64::from(gap))
                                .keyed_children(cells),
                        ));
                        continue;
                    }
                    if run
                        .iter()
                        .any(|child| self.child_hint(child).size == SizeRule::Fill)
                    {
                        let columns = run.iter().map(|child| {
                            if self.child_hint(child).size == SizeRule::Fill {
                                GridLength::Star(1.0)
                            } else {
                                GridLength::Auto
                            }
                        });
                        let cells = run.iter().enumerate().map(|(column, child)| {
                            KeyedView::new(
                                child.id.to_string(),
                                Border::new()
                                    .grid_column(column as i32)
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .content(self.member(child, &node.children)),
                            )
                        });
                        views.push(KeyedView::new(
                            format!("line-{line}"),
                            Grid::new()
                                .columns(columns)
                                .column_spacing(f64::from(gap))
                                .keyed_children(cells),
                        ));
                        continue;
                    }
                    let cells: Vec<KeyedView> = run
                        .iter()
                        .map(|child| {
                            KeyedView::new(
                                child.id.to_string(),
                                wrapped_cell(
                                    self.member(child, &node.children),
                                    hints.align,
                                    self.child_hint(child).form_span,
                                ),
                            )
                        })
                        .collect();
                    views.push(KeyedView::new(
                        format!("line-{line}"),
                        StackPanel::new()
                            .orientation(Orientation::Horizontal)
                            .spacing(f64::from(gap))
                            .keyed_children(cells),
                    ));
                }
                return StackPanel::new()
                    .orientation(Orientation::Vertical)
                    .spacing(f64::from(gap))
                    .keyed_children(views)
                    .into();
            }
            _ if hints.shares
                && axis == Axis::Horizontal
                && node.children.iter().any(takes_the_room) =>
            {
                // A stack offers its children unbounded width, so a picture beside a column
                // would run past the page. A grid shares what the page has: a part that
                // fills takes a star column, the rest what they need.
                let kids: Vec<&TreeNode> = node
                    .children
                    .iter()
                    .filter(|child| {
                        shown(child, self.compact)
                            && !paint::is_consumed_description(child, &node.children)
                    })
                    .collect();
                let columns = kids.iter().map(|child| {
                    if takes_the_room(child) {
                        GridLength::Star(1.0)
                    } else {
                        GridLength::Auto
                    }
                });
                let asked: Vec<Option<u32>> = kids
                    .iter()
                    .map(|child| (!takes_the_room(child)).then(|| self.part_width(child)))
                    .collect();
                let row = self.room.get();
                let star = paint::star_room(row, self.gap(node) as u32, &asked);
                if paint::shared_heading_row(node, self.compact) {
                    // Measure both headings at their actual column width. The taller one
                    // sets the start of the second row, even after a locale change.
                    self.room.set(star);
                    let mut cells = Vec::new();
                    for (column, group) in kids.iter().enumerate() {
                        for (line, part) in group.children.iter().enumerate() {
                            cells.push(KeyedView::new(
                                part.id.to_string(),
                                Border::new()
                                    .grid_column(column as i32)
                                    .grid_row(line as i32)
                                    .vertical_alignment(if self.shared.contains_key(&part.id) {
                                        VerticalAlignment::Stretch
                                    } else {
                                        VerticalAlignment::Top
                                    })
                                    .content(self.member(part, &group.children)),
                            ));
                        }
                    }
                    self.room.set(row);
                    return Grid::new()
                        .columns(columns)
                        .rows([GridLength::Auto, GridLength::Auto])
                        .column_spacing(self.gap(node))
                        .row_spacing(self.gap(kids[0]))
                        .keyed_children(cells)
                        .into();
                }
                let cells: Vec<KeyedView> = kids
                    .iter()
                    .zip(&asked)
                    .enumerate()
                    .map(|(column, (child, asked))| {
                        self.room.set(asked.map_or(star, |_| row));
                        KeyedView::new(
                            child.id.to_string(),
                            Border::new()
                                .grid_column(column as i32)
                                .vertical_alignment(cross_vertical(
                                    hints.align,
                                    self.child_hint(child).form_span,
                                ))
                                .content(self.member(child, &node.children)),
                        )
                    })
                    .collect();
                self.room.set(row);
                return Grid::new()
                    .columns(columns)
                    .column_spacing(self.gap(node))
                    .keyed_children(cells)
                    .into();
            }
            _ if let Some(end) = paint::end_run(node, axis) => {
                // The run of buttons stands against the end of the line; what comes before
                // it takes the rest of the line.
                let before = node.children[..end]
                    .iter()
                    .filter(|child| {
                        shown(child, self.compact)
                            && !paint::is_consumed_description(child, &node.children)
                    })
                    .count();
                let mut lead = self.aligned_children(node, axis, hints.align);
                let trail = lead.split_off(before);
                views.extend(lead);
                let gap = self.gap(node);
                return Grid::new()
                    .columns([GridLength::Star(1.0), GridLength::Auto])
                    .column_spacing(gap)
                    .keyed_children([
                        KeyedView::new(
                            "lead",
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(gap)
                                .keyed_children(views),
                        ),
                        KeyedView::new(
                            "end",
                            Border::new().grid_column(1).content(
                                StackPanel::new()
                                    .orientation(Orientation::Horizontal)
                                    .spacing(gap)
                                    .keyed_children(trail),
                            ),
                        ),
                    ])
                    .into();
            }
            _ => views.extend(self.aligned_children(node, axis, hints.align)),
        }
        StackPanel::new()
            .orientation(orientation)
            .spacing(self.gap(node))
            .keyed_children(views)
            .into()
    }

    /// The header line under the native title bar: the status line and the switch in core
    /// order, packed at the end of the line when the header trails. The switch keeps its own
    /// name for assistive technology; the line beside it is the only visible text.
    pub(super) fn header(&self, node: &TreeNode) -> View {
        let drawn = DrawnValues::for_design(Design::Windows);
        let hints = container_hints(node, self.compact, &drawn);
        let row = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(f64::from(
                self.table.spacing(hints.gap.unwrap_or(Spacing::Related)),
            ))
            .keyed_children(node.children.iter().map(|child| {
                KeyedView::new(
                    child.id.to_string(),
                    Border::new()
                        .vertical_alignment(cross_vertical(
                            hints.align,
                            self.child_hint(child).form_span,
                        ))
                        .content(self.part(child)),
                )
            }));
        Border::new()
            .padding(Thickness::uniform(self.padding(node)))
            .horizontal_alignment(if hints.trail {
                HorizontalAlignment::Right
            } else {
                HorizontalAlignment::Left
            })
            .content(row)
            .into()
    }

    /// The footer of a surface: a rule across its top, its reason and buttons under it.
    pub(super) fn footer(&self, node: &TreeNode) -> View {
        Border::new()
            .border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
            .border_brush(ThemeBrush::CardStroke)
            .content(self.group(node))
            .into()
    }

    pub(super) fn in_card_group(&self, node: &TreeNode) -> View {
        let outer = self.in_card.replace(true);
        let view = self.group(node);
        self.in_card.set(outer);
        view
    }

    /// `.group`: the title over the rows, each row a card of its own (`.list > .row`).
    pub(super) fn framed_group(&self, node: &TreeNode) -> View {
        let drawn = DrawnValues::for_design(Design::Windows);
        // The core's flush card of rows is the `.list`: its rows are the cards, not the card.
        let members: Vec<&TreeNode> = node
            .children
            .iter()
            .flat_map(|child| {
                if is_row_list(child) {
                    child.children.iter().collect()
                } else {
                    vec![child]
                }
            })
            .collect();
        let siblings: Vec<TreeNode> = members.iter().map(|child| (*child).clone()).collect();
        StackPanel::new()
            .spacing(f64::from(drawn.group_heading_gap))
            .keyed_children([
                KeyedView::new("heading", self.group_heading(node)),
                KeyedView::new("rows", self.row_cards(&siblings, self.gap(node))),
            ])
            .into()
    }

    /// `.list>.row`: the rows of a list `gap` apart, each a card of its own.
    pub(super) fn row_cards(&self, siblings: &[TreeNode], gap: f64) -> View {
        let rows: Vec<KeyedView> = siblings
            .iter()
            .filter(|child| {
                shown(child, self.compact) && !paint::is_consumed_description(child, siblings)
            })
            .map(|child| {
                let view = self.member(child, siblings);
                let view: View = if is_row_card(child) {
                    self.chrome(Border::new().content(view), true)
                } else {
                    view
                };
                KeyedView::new(child.id.to_string(), view)
            })
            .collect();
        StackPanel::new().spacing(gap).keyed_children(rows).into()
    }

    /// The frame of a card: the drawn border, fill and radius, shared by boxed lists,
    /// boxed rows and framed groups.
    /// A list the reader reorders: its rows are the items of a native `ListView` that drags
    /// them, and a drop goes back to the core as the dragged row and the row whose place it took.
    /// The children that are no row (the row that adds one) stay under the list, in place.
    pub(super) fn reorderable_list(&self, node: &TreeNode) -> View {
        let (rows, rest): (Vec<&TreeNode>, Vec<&TreeNode>) = node
            .children
            .iter()
            .filter(|child| {
                shown(child, self.compact) && !paint::is_consumed_description(child, &node.children)
            })
            .partition(|child| child.kind == NodeKind::ListRow);
        let before: Vec<Key> = rows
            .iter()
            .map(|row| Key::from(row.id.to_string()))
            .collect();
        let ids: Vec<NodeId> = rows.iter().map(|row| row.id.clone()).collect();
        let sender = self.context.sender();
        let list = ListView::new()
            .automation_name(self.spoken(node))
            .can_drag_items(true)
            .can_reorder_items(true)
            .allow_drop(true)
            .items(rows.iter().map(|row| {
                DataItem::new(row.id.to_string(), self.spoken(row))
                    .content(self.member(row, &node.children))
            }))
            .on_reordered(move |after: Vec<Key>| {
                if let Some((from, to)) = dragged(&before, &after) {
                    let _ = sender.send(Message::Reorder(ids[from].clone(), ids[to].clone()));
                }
            });
        // Native selection covers keyboard and pointer input. Only cycle rows
        // have a detail view. Other draggable lists keep their own controls.
        let list = if rows.first().is_some_and(|row| row.look == Look::CycleRow) {
            let selected = rows
                .iter()
                .position(|row| row.state == NodeState::Checked(true));
            let targets: Vec<_> = rows.iter().map(|row| row.id.clone()).collect();
            let sender = self.context.sender();
            list.selection_mode(ListViewSelectionMode::Single)
                .selected_index(selected)
                .on_selection_changed(move |index: Option<usize>| {
                    if let Some(id) = index.and_then(|i| targets.get(i)) {
                        let _ = sender.send(Message::Control(id.clone(), Edit::Press));
                    }
                })
        } else {
            list.selection_mode(ListViewSelectionMode::None)
        };
        let mut views = vec![KeyedView::new("rows", list)];
        views.extend(
            rest.into_iter().map(|child| {
                KeyedView::new(child.id.to_string(), self.member(child, &node.children))
            }),
        );
        let frame = self.card_frame(Border::new());
        // shortcut: the `ListView` binding reports no focused item, so Alt + an arrow moves the
        // shown row (the one a press picks); track the focused item once the binding exposes it.
        let frame = match rows
            .iter()
            .find(|row| row.state == NodeState::Checked(true))
        {
            Some(shown_row) => {
                let id = shown_row.id.clone();
                let sender = self.context.sender();
                frame.on_preview_key_down(RoutedCallback::new(move |info: KeyEventInfo| {
                    let mods = ChordMods {
                        control: info.modifiers.contains(InputModifiers::CONTROL),
                        alt: info.modifiers.contains(InputModifiers::ALT)
                            || info.status.is_menu_down,
                        shift: info.modifiers.contains(InputModifiers::SHIFT),
                        super_key: info.modifiers.contains(InputModifiers::WINDOWS),
                    };
                    order_arrow(info.key.0, mods)
                        .is_some_and(|arrow| sender.send(Message::Order(id.clone(), arrow)))
                }))
            }
            None => frame,
        };
        frame
            .content(StackPanel::new().keyed_children(views))
            .into()
    }

    pub(super) fn card_frame(&self, row: Border) -> Border {
        let drawn = DrawnValues::for_design(Design::Windows);
        row.border_thickness(Thickness::uniform(f64::from(drawn.card.border_width)))
            .border_brush(ThemeBrush::CardStroke)
            .background(ThemeBrush::CardBackground)
            .corner_radius(f64::from(drawn.card.radius))
    }

    /// The card of a row: the drawn border, fill, radius and the height of one row.
    pub(super) fn chrome(&self, row: Border, full: bool) -> View {
        let drawn = DrawnValues::for_design(Design::Windows);
        let sides = Thickness::new(
            f64::from(drawn.card.padding_inline),
            f64::from(drawn.card.padding_block),
            f64::from(drawn.card.padding_inline),
            f64::from(drawn.card.padding_block),
        );
        let row = row.padding(sides);
        if !full {
            return row.into();
        }
        self.card_frame(row)
            .min_height(f64::from(self.table.metric(Measure::SingleRowHeight)))
            .into()
    }
}
