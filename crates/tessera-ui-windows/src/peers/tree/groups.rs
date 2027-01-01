// SPDX-License-Identifier: GPL-3.0-or-later
//! Groups of rows: their header, footer, frame and card.

mod layout;
use super::*;
pub(crate) use layout::order_key;
use tessera_ui::toolkit::layout::{
    CompactWrap, TrackShare, WrapTrack, segment_widths, segments_share_line,
};

impl Painter<'_, '_> {
    pub(super) fn group(&self, node: &TreeNode) -> View {
        // A topology selector is the canvas. Painting the chips as a
        // row as well would be a second set of monitor tabs.
        if let Some(selector) = paint::monitor_paint(node) {
            return self.monitor_selector(node, &selector);
        }
        // Each window of an area is a card of its own, as each row of a flush card is.
        if node.kind == NodeKind::List
            && !node.children.is_empty()
            && node.children.iter().all(|row| row.look == Look::WindowRow)
        {
            let gap = LayoutSpec::of(NodeKind::Group).gap;
            return self.row_cards(&node.children, spacing(&self.table, gap));
        }
        let drawn = DrawnValues::for_design(Design::Windows);
        let hints = container_hints(node, self.compact, &drawn);
        if frames_rows(node, self.in_card.get(), hints.axis) {
            return self.framed_group(node);
        }
        let axis = hints.axis;
        let show_title = tessera_ui::toolkit::realize::winui_group_shows_title(node);
        let orientation = match axis {
            Axis::Horizontal
                if hints.grid.is_none() && !paint::is_lone_part(node, axis, self.compact) =>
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
        let grid = self.container_hint(node).grid;
        let auto = tessera_ui::toolkit::layout::compact_auto_grid(
            grid,
            self.compact,
            node.children.len(),
            self.room.get(),
        );
        match (grid, auto) {
            (_, Some((columns, room))) => {
                let gap = self.gap(node);
                let kids: Vec<&TreeNode> = node
                    .children
                    .iter()
                    .filter(|child| {
                        shown(child, self.compact)
                            && !paint::is_consumed_description(child, &node.children)
                    })
                    .collect();
                for (line, pair) in kids.chunks(columns).enumerate() {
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
                            .max_width(f64::from(room))
                            .horizontal_alignment(HorizontalAlignment::Left)
                            .columns((0..columns).map(|_| GridLength::Star(1.0)))
                            .column_spacing(gap)
                            .keyed_children(cells),
                    ));
                }
            }
            (Some((minimum, columns)), _) if columns > 1 && node.children.len() > 1 => {
                let gap = self.gap(node);
                let gap_units = hints.resolved_gap(&self.table);
                let columns = tessera_ui::toolkit::layout::grid_columns(
                    self.room.get(),
                    gap_units,
                    self.table.metric(minimum),
                    columns,
                    node.children.len(),
                ) as usize;
                let cells = node
                    .children
                    .iter()
                    .filter(|child| {
                        shown(child, self.compact)
                            && !paint::is_consumed_description(child, &node.children)
                    })
                    .enumerate()
                    .map(|(index, child)| {
                        KeyedView::new(
                            child.id.to_string(),
                            Border::new()
                                .grid_row((index / columns) as i32)
                                .grid_column((index % columns) as i32)
                                .content(self.member(child, &node.children)),
                        )
                    });
                views.push(KeyedView::new(
                    "grid",
                    Grid::new()
                        .columns((0..columns).map(|_| GridLength::Star(1.0)))
                        .rows((0..node.children.len().div_ceil(columns)).map(|_| GridLength::Auto))
                        .column_spacing(gap)
                        .row_spacing(gap)
                        .keyed_children(cells),
                ));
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
                let packing = CompactWrap::new(
                    self.compact,
                    self.child_hint(node).compact,
                    self.room.get(),
                    drawn.page_padding_compact,
                    hints.resolved_gap(&self.table),
                    hints.pad_name,
                    &self.table,
                );
                let gap = packing.gap();
                let equal = segments_share_line(&node.layout, node.look, self.compact);
                let widths: Vec<u32> = kids
                    .iter()
                    .map(|child| {
                        let hint = self.child_hint(child);
                        let least = hint
                            .line_least(child.kind)
                            .map(|least| self.table.metric(least))
                            .or_else(|| self.kept_run(child));
                        packing
                            .part_width(hint.size, hint.own_line, least, || self.part_width(child))
                    })
                    .collect();
                let lines = flow_lines_with_breaks(
                    &widths,
                    packing.room(),
                    |_| gap,
                    |index| self.child_hint(kids[index]).keeps_with_previous,
                    |index| self.child_hint(kids[index]).can_break_before,
                );
                let mut whole = std::mem::take(&mut views);
                for (line, run) in lines.into_iter().enumerate() {
                    if let [only] = &kids[run.clone()]
                        && only.kind == NodeKind::Choice
                    {
                        views.push(KeyedView::new(format!("line-{line}"), self.control(only)));
                        continue;
                    }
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
                    if equal {
                        let own: Vec<i32> = widths[run.clone()].iter().map(|&w| w as i32).collect();
                        let room = self.room.get() as i32 - 2 * self.padding(node) as i32;
                        let parts = segment_widths(&own, room, gap as i32);
                        let cells: Vec<KeyedView> = kids[run]
                            .iter()
                            .zip(parts)
                            .map(|(child, part)| {
                                self.segment.set(Some(part as u32));
                                let view = self.member(child, &node.children);
                                self.segment.set(None);
                                KeyedView::new(child.id.to_string(), view)
                            })
                            .collect();
                        views.push(KeyedView::new(
                            format!("line-{line}"),
                            StackPanel::new()
                                .orientation(Orientation::Horizontal)
                                .spacing(f64::from(gap))
                                .keyed_children(cells),
                        ));
                        continue;
                    }
                    let widths = &widths[run.clone()];
                    let run = &kids[run];
                    let tracks = WrapTrack::for_line(
                        run.iter()
                            .map(|child| (child.kind, self.child_hint(child).size)),
                    );
                    let share = |child: &TreeNode| {
                        let hint = self.child_hint(child);
                        tracks.track(child.kind, hint.size, hint.keeps_widest)
                    };
                    let columns = || {
                        run.iter().map(|child| match share(child) {
                            TrackShare::Equal => GridLength::Star(1.0),
                            TrackShare::Intrinsic => GridLength::Auto,
                        })
                    };
                    if tracks == WrapTrack::Fields {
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
                                .columns(columns())
                                .column_spacing(f64::from(gap))
                                .keyed_children(cells),
                        ));
                        continue;
                    }
                    if tracks == WrapTrack::Fill {
                        // A part that fills breaks its own lines in the room of its column.
                        let row = self.room.get();
                        let asked: Vec<Option<u32>> = run
                            .iter()
                            .zip(widths)
                            .map(|(child, width)| {
                                (share(child) == TrackShare::Intrinsic).then_some(*width)
                            })
                            .collect();
                        let star = paint::star_room(row, gap, &asked);
                        let cells: Vec<KeyedView> = run
                            .iter()
                            .zip(&asked)
                            .enumerate()
                            .map(|(column, (child, asked))| {
                                self.room.set(asked.map_or(star, |_| row));
                                KeyedView::new(
                                    child.id.to_string(),
                                    Border::new()
                                        .grid_column(column as i32)
                                        .vertical_alignment(VerticalAlignment::Center)
                                        .content(self.member(child, &node.children)),
                                )
                            })
                            .collect();
                        self.room.set(row);
                        views.push(KeyedView::new(
                            format!("line-{line}"),
                            Grid::new()
                                .columns(columns())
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
                let between = hints.resolved_line_gap(&self.table);
                whole.push(KeyedView::new(
                    "lines",
                    StackPanel::new()
                        .spacing(f64::from(between))
                        .keyed_children(views),
                ));
                return StackPanel::new()
                    .spacing(f64::from(gap))
                    .keyed_children(whole)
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
}
