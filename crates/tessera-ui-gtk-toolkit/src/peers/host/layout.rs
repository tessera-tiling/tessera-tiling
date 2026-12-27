// SPDX-License-Identifier: GPL-3.0-or-later
//! How a host lays out its children: the hints the core gives, the flow, compact mode and which children it shows.

use super::*;

impl Host {
    /// Lays the children out with the structure of the form the container is in.
    pub(in crate::peers) fn lay_out(&self) {
        let Some(forms) = self.forms.get() else {
            return;
        };
        let hint = forms[usize::from(self.compact.get())];
        self.hint.set(Some(hint));
        let table = self.table();
        if let Slots::Row { line, .. } = &self.slots
            && let Some(measure) = self.row_least.get()
        {
            // The least is the height of the whole row, pad included: the line stands inside
            // the pad of the form in use, so it takes the least less the pad above and below.
            let block = match hint.pad {
                Some(Inset::Drawn { block, .. }) => block,
                Some(Inset::Space(name)) => table.spacing(name),
                Some(Inset::Metric(name)) => table.metric(name),
                _ => 0,
            };
            line.set_size_request(-1, px(table.metric(measure).saturating_sub(2 * block)));
        }
        let orientation = match hint.axis {
            Axis::Horizontal => gtk4::Orientation::Horizontal,
            Axis::Vertical => gtk4::Orientation::Vertical,
        };
        // A row's title and its children share one line: the line follows the row's axis, so
        // the compact form puts the children under the title.
        if let Slots::Row {
            line, flow, under, ..
        } = &self.slots
        {
            let stacked = orientation == gtk4::Orientation::Vertical;
            // A row of a table on one line puts its title and parts in the columns the core
            // declares for every row of the table, so they line up with the head's.
            let gap = hint
                .drawn_gap
                .unwrap_or_else(|| hint.gap.map(|gap| table.spacing(gap)).unwrap_or_default());
            row_columns::RowColumns::apply(
                line.upcast_ref(),
                flow.upcast_ref(),
                hint.columns
                    .filter(|_| !stacked)
                    .map(|columns| (columns, gap)),
            );
            let boxed = box_orientation(line, orientation);
            // A child that asks to fill (a custom row with no title of its own) takes the line
            // from the title, which then gives its room up.
            let fills = !stacked
                && self
                    .entries
                    .borrow()
                    .iter()
                    .any(|entry| matches!(entry.hint.size, SizeRule::Fill));
            // Only a row with a title trails its parts after it; a row without one leads with
            // its parts, in the column of the parts of its titled siblings.
            let titled = self.titled.get();
            // The gap of the row parts a title from the controls; read from the node on every
            // pass, so a patched row has the gap a fresh one has. The columns of a table hold
            // their gap themselves.
            if boxed {
                line.set_spacing(if titled { px(gap) } else { 0 });
            }
            let stretch = hint.align == Align::Stretch || fills;
            // The texts box is the title's and description's parent: a leading diagram is the
            // line's first child and keeps the size the core gave it.
            if let Some(texts) = under.parent() {
                texts.set_hexpand(titled && !fills);
            }
            flow.set_hexpand(stretch);
            flow.set_halign(if stretch {
                gtk4::Align::Fill
            } else if stacked || !titled {
                gtk4::Align::Start
            } else {
                gtk4::Align::End
            });
        }
        if let Some(group) = self.fraction_flow.borrow().as_ref() {
            group.set_orientation(orientation);
        }
        if let Some(flow) = self.slots.flow() {
            // A group that wraps lays its children on lines while its form runs across; a form
            // that stacks them has the box's own layout back.
            if (hint.wrap
                || self.entries.borrow().iter().any(|entry| {
                    entry.hint.give_way == tessera_ui::toolkit::layout::GiveWay::Early
                }))
                && hint.axis == Axis::Horizontal
                && matches!(self.slots, Slots::Flow(_) | Slots::Row { .. })
            {
                let gap = hint
                    .drawn_gap
                    .unwrap_or_else(|| hint.gap.map_or(0, |g| table.spacing(g)));
                let line = hint.line_gap.map_or(gap, |g| table.spacing(g));
                inline_flow::InlineFlow::ensure_row(flow, px(line));
                inline_flow::InlineFlow::set_column_gap(flow, px(gap));
            } else {
                inline_flow::InlineFlow::release(flow, orientation);
            }
            for entry in self.entries.borrow().iter() {
                self.mark_flow(entry, &hint);
            }
            // The lines follow the classes just set, which GTK does not measure by itself.
            flow.queue_resize();
            if box_orientation(flow, orientation) {
                flow.set_spacing(NO_GAP);
            }
            // Each edge as (start, end, block); a start inset stands at the start edge only.
            let (start, end, block) = hint
                .pad
                .map(|inset| match inset {
                    Inset::Space(name) => {
                        let by = px(table.spacing(name));
                        (by, by, by)
                    }
                    Inset::Metric(name) => {
                        let by = px(table.metric(name));
                        (by, by, by)
                    }
                    // The line above the node (`top`) is the node's own CSS border and padding.
                    Inset::Drawn { inline, block, .. } => (px(inline), px(inline), px(block)),
                    Inset::Start(name) => (px(table.spacing(name)), 0, 0),
                })
                .unwrap_or_default();
            let pad = block;
            // A container without padding in either form must not zero `flow`'s margins,
            // because for `Slots::Flow` `flow` is also the node's widget whose outer gap
            // margin is owned by its parent's `arrange`.
            if let Slots::Row { line, below, .. } = &self.slots {
                // A row is padded as a whole: its words and its controls stand inside the
                // pad, not only the controls.
                if forms[0].pad.is_some() || forms[1].pad.is_some() {
                    line.set_margin_top(block);
                    line.set_margin_bottom(block);
                    line.set_margin_start(start);
                    line.set_margin_end(end);
                    below.set_margin_start(start);
                    below.set_margin_end(end);
                }
            } else if (forms[0].pad.is_some() || forms[1].pad.is_some())
                // An indent stands at the start of the group only; the parent's `arrange` sets it
                // with the gap, so the two never overwrite one another.
                && !matches!(hint.pad, Some(Inset::Start(_)))
                // A banner's own style pads the strip; its body adds none of the declared pad.
                && !flow.has_css_class(BANNER_BODY_CLASS)
                // The slot of a toast for its action takes room only while it holds one.
                && !(self.entries.borrow().is_empty()
                    && flow
                        .parent()
                        .is_some_and(|parent| parent.has_css_class(TOAST_CLASS)))
            {
                // The top and the start of the node's own widget are the parent's `arrange`: a
                // write here after it would leave the group padded as a patch left it only.
                if !self.own_flow.get() {
                    // The title of a group that is a row stands inside the pad, over its lines.
                    let title = flow
                        .prev_sibling()
                        .filter(|title| title.has_css_class(factory::ROW_TITLE_CLASS));
                    if let Some(title) = &title {
                        title.set_margin_top(block);
                    }
                    flow.set_margin_top(if title.is_some() { 0 } else { block });
                    flow.set_margin_start(start);
                }
                flow.set_margin_bottom(if matches!(self.slots, Slots::Alert { .. }) {
                    0
                } else {
                    block
                });
                flow.set_margin_end(end);
            }
            if let Slots::Alert { buttons, .. } = &self.slots {
                // The footer sits under the body: a gap between them, the page's space around.
                buttons.set_margin_top(hint.gap.map_or(0, |gap| px(table.spacing(gap))));
                buttons.set_margin_bottom(pad);
                buttons.set_margin_start(pad);
                buttons.set_margin_end(pad);
            }
        }
        if let Slots::Wrap(wrap) = &self.slots {
            let column = hint
                .drawn_gap
                .unwrap_or_else(|| hint.gap.map(|gap| table.spacing(gap)).unwrap_or_default());
            let line = hint.line_gap.map_or(column, |gap| table.spacing(gap));
            let margin = 2 * self.board_margin.get();
            wrap.set_row_spacing(line + margin);
            wrap.set_column_spacing(column + margin);
        }
        let entries = self.entries.borrow();
        if let Slots::Wrap(wrap) = &self.slots {
            if let Some((least, max)) = self.grid.get() {
                // A grid reflows with the room it is given, by the core's column rule.
                factory::lay_out_grid(wrap, least, self.track.get(), max);
            } else if !wrap.has_css_class(factory::BOARD_CLASS) {
                // The area board keeps the cards a line holds by the core's board rule.
                let most = entries.len();
                wrap.set_max_children_per_line(u32::try_from(most.max(1)).unwrap_or(1));
            }
        }
        for at in 0..entries.len() {
            self.arrange(&entries, at);
        }
    }

    /// Whether no child before `at` keeps a place in the flow.
    pub(in crate::peers) fn first_in_flow(entries: &[Entry], at: usize) -> bool {
        // The buttons of a question and the leading items of a row run on lines of their own:
        // each group counts among itself.
        let slot = entries[at].slot;
        if matches!(slot, Some(Slot::Footer | Slot::BeforeTitle)) {
            return !entries[..at].iter().any(|entry| entry.slot == slot);
        }
        !entries[..at].iter().any(|entry| {
            entry.slot.is_some_and(|slot| {
                !matches!(
                    slot,
                    Slot::Overlay
                        | Slot::Below
                        | Slot::UnderTitle
                        | Slot::Footer
                        | Slot::BeforeTitle
                )
            })
        })
    }

    /// Puts `widget` in the middle band of a window, after what the node `after` placed there.
    pub(in crate::peers) fn mount_after(&self, after: &NodeId, widget: &gtk4::Widget) -> bool {
        let Slots::Shell(shell) = &self.slots else {
            return false;
        };
        let entries = self.entries.borrow();
        let placed = entries
            .iter()
            .find(|entry| &entry.id == after)
            .and_then(|entry| entry.placed.as_ref());
        insert_in(&shell.middle, widget, placed);
        true
    }

    /// Moves the container to the compact form or back: a node the form hides goes, a node that
    /// exists only in it comes, and the structure follows the rule of the owner. A container in
    /// a table the core folds stays in the compact form.
    pub(in crate::peers) fn set_compact(&self, compact: bool) {
        let compact = compact || self.folded.get();
        self.compact.set(compact);
        if let Slots::Shell(shell) = &self.slots {
            shell.set_compact(compact);
        }
        for entry in self.entries.borrow().iter() {
            self.show_for(entry);
            if matches!(self.slots, Slots::Shell(_)) {
                // Stacked, the page takes the height the sidebar's place leaves.
                entry
                    .widget
                    .set_vexpand(compact && matches!(entry.hint.size, SizeRule::Fill));
            }
        }
        self.lay_out();
    }

    /// A row that wraps now (`hint.wrap`): its children that span the compact line take
    /// one of their own when in the compact form.
    pub(in crate::peers) fn mark_flow(&self, entry: &Entry, hint: &ContainerHint) {
        let Some(flow) = self.slots.flow() else {
            return;
        };
        inline_flow::mark_give_way(&entry.widget, entry.hint.give_way);
        let flowing = hint.wrap;
        if flowing {
            flow.add_css_class(inline_flow::FLOWING);
        } else {
            flow.remove_css_class(inline_flow::FLOWING);
        }
        if flowing && self.compact.get() && entry.own_line {
            entry.widget.add_css_class(inline_flow::FULL);
        } else {
            entry.widget.remove_css_class(inline_flow::FULL);
        }
    }

    /// Shows, hides and caps a child as the compact rule of its node says in the form now.
    pub(in crate::peers) fn show_for(&self, entry: &Entry) {
        let compact = self.compact.get();
        match entry.hint.compact {
            Compact::Hide => entry.widget.set_visible(!compact),
            Compact::Only => entry.widget.set_visible(compact),
            Compact::Keep | Compact::Stack | Compact::Wrap | Compact::Inset | Compact::Indent => {}
        }
        // A scrolling list is as tall as its rows, up to the cap the core declares for the compact form.
        if let Some(scrolled) = entry
            .widget
            .downcast_ref::<gtk4::ScrolledWindow>()
            .filter(|_| entry.hint.scrolls)
        {
            let cap = entry.hint.compact_max_height.filter(|_| self.compact.get());
            scrolled.set_propagate_natural_height(cap.is_some());
            scrolled.set_max_content_height(cap.map_or(-1, px));
        }
    }

    /// Aligns a child across the axis of its container and sizes it along it.
    pub(in crate::peers) fn arrange(&self, entries: &[Entry], at: usize) {
        let (entry, first) = (&entries[at], Self::first_in_flow(entries, at));
        let (Some(slot), Some(hint)) = (entry.slot, self.hint.get()) else {
            return;
        };
        if matches!(slot, Slot::Overlay | Slot::Below | Slot::UnderTitle) {
            return;
        }
        // The core draws the rule a row declares only after a sibling (`.list > .row + .row`)
        // or under the header of a fold (`.fold > .row`), where it gives the rule its space.
        if entry.kind == NodeKind::ListRow && entry.hint.ruled {
            let fold = self.slots.flow().is_some_and(|flow| {
                flow.has_css_class(crate::preferences::widgets::common::FOLD_BODY_CLASS)
            });
            if first && !fold {
                entry.widget.remove_css_class(factory::DIVIDED_CLASS);
            } else {
                entry.widget.add_css_class(factory::DIVIDED_CLASS);
            }
        }
        let axis = self.slots.axis(slot, hint);
        if self.slots.flow().is_some() || matches!(self.slots, Slots::Rows(_)) {
            let space = |name| px(self.table().spacing(name));
            let rule = self.table().sidebar_separator();
            let follows_rule = at > 0 && entries[at - 1].kind == NodeKind::Separator;
            // The drawn gap of the look box first, as `solve` reads it: the spacing
            // name is the fallback where the look box draws no gap of its own.
            // A sidebar rule keeps the prototype's gaps, not the list gap: `gap_above`
            // over the line and `gap_below` under it.
            let before = if entry.kind == NodeKind::Separator && !first {
                px(rule.0)
            } else if follows_rule {
                px(rule.2)
            } else {
                match (first, entry.hint.lead) {
                    (false, Some(name)) => space(name),
                    (false, None) => hint.drawn_gap.map_or_else(|| hint.gap.map_or(0, space), px),
                    _ => 0,
                }
            };
            let (start, top) = match axis {
                // InlineFlow puts the column gap between neighbors, never before a new line.
                Axis::Horizontal
                    if hint.wrap && matches!(self.slots, Slots::Flow(_) | Slots::Row { .. }) =>
                {
                    let gap = hint.drawn_gap.map_or_else(|| hint.gap.map_or(0, space), px);
                    ((before - gap).max(0), 0)
                }
                Axis::Horizontal => (before, 0),
                Axis::Vertical => (
                    // A caption stands past the round control of the radio it explains.
                    entry.hint.note_inset.map_or(0, px),
                    before,
                ),
            };
            // A group indented in the compact form stands that far in, beside the gap.
            let indent = match entry.indent {
                Some(name) if self.compact.get() => space(name),
                _ => 0,
            };
            entry.widget.set_margin_start(start + indent);
            entry.widget.set_margin_top(top);
        }
        // An anchored child (the toast) keeps the place its anchor gave it.
        if (self.slots.flow().is_some() || matches!(self.slots, Slots::Rows(_)))
            && entry.hint.anchor.is_none()
        {
            align_across(&entry.widget, axis, hint.align, entry.kind, entry.hint.span);
            // A box the core caps across a stack keeps its own width, not the row's: GTK has
            // no maximum size, so it stands at the start at the width its value column asks.
            // A libadwaita row is a whole row of its list and spans it.
            if axis == Axis::Vertical
                && entry.hint.max_width.is_some()
                && matches!(entry.kind, NodeKind::Entry | NodeKind::Number)
                && !entry.widget.is::<gtk4::ListBox>()
            {
                entry.widget.set_halign(gtk4::Align::Start);
            }
        }
        if let Some(group) = self.fraction_flow.borrow().as_ref() {
            group.set_rule(&entry.widget, entry.hint.size);
        }
        self.mark_flow(entry, &hint);
        size_along(
            &entry.widget,
            axis,
            entry.hint.region,
            entry.hint.size,
            &self.table(),
        );
        // A line whose buttons stand at its end gives the room before them to its first button,
        // as `solve` places the run of buttons; a stacked line keeps the place its form gives.
        if self.buttons_end.get()
            && entry.kind == NodeKind::Button
            && entries[..at]
                .iter()
                .all(|before| before.slot != entry.slot || before.kind != NodeKind::Button)
        {
            let ends = axis == Axis::Horizontal;
            entry.widget.set_hexpand(ends);
            if ends {
                entry.widget.set_halign(gtk4::Align::End);
            }
        }
    }

    /// Scrolls the child `id` into view.
    pub(in crate::peers) fn reveal(&self, id: &NodeId) {
        let entries = self.entries.borrow();
        let Some(placed) = entries
            .iter()
            .find(|entry| &entry.id == id)
            .and_then(|entry| entry.placed.as_ref())
        else {
            return;
        };
        let Some(scrolled) = placed
            .ancestor(gtk4::ScrolledWindow::static_type())
            .and_downcast::<gtk4::ScrolledWindow>()
        else {
            return;
        };
        let Some(content) = scrolled.child() else {
            return;
        };
        if let Some(bounds) = placed.compute_bounds(&content) {
            scrolled.vadjustment().set_value(f64::from(bounds.y()));
        }
    }

    pub(in crate::peers) fn anchor(&self) -> Option<gtk4::Widget> {
        match &self.slots {
            Slots::Anchor(anchor) => Some(anchor.clone()),
            _ => None,
        }
    }

    /// Takes the structure of `node`, which owns this container, in both forms (and what it does
    /// in the compact one), and gives it to the children. A card is padded by its drawn values
    /// (the resolver reads them), which its frame carries; the container adds no inset of its own.
    pub(in crate::peers) fn apply_hint(&self, node: &ResolvedNode) {
        let form = |compact| {
            let hint = container_form(&node.layout, node.look, compact, &node.drawn);
            // A card and a banner are padded by their drawn values (the CSS of the frame).
            if matches!(node.kind, NodeKind::Card | NodeKind::Banner) {
                return ContainerHint { pad: None, ..hint };
            }
            // A page pads its sides by the page space and its top and bottom by the page's own
            // block padding, as the resolver does.
            if node.kind == NodeKind::Page && matches!(hint.pad, Some(Inset::Space(Spacing::Page)))
            {
                let table = self.table();
                return ContainerHint {
                    pad: Some(Inset::Drawn {
                        inline: table.spacing(Spacing::Page),
                        block: table.shell_frame(ShellFrame::PageBlock),
                        top: 0,
                    }),
                    ..hint
                };
            }
            // A row of a list holds its parts in by the side pad and the row pad, unless a look
            // gives it a box of its own. The core's hint carries the pads of a look's box, but
            // the row pads come from the table, which the hint does not see, so the row takes
            // them from the table by the core's names. A form row's look box carries the card's
            // block pad; the prototype's row pad is taller. The inline pad stays the look box's:
            // the table's 12px inline pad shifts an end-aligned control past the alignment tolerance.
            if node.look == Look::FormRow || (node.kind == NodeKind::ListRow && hint.pad.is_none())
            {
                let table = self.table();
                let inline = match hint.pad {
                    Some(Inset::Drawn { inline, .. }) => inline,
                    _ => table.spacing(Spacing::RowPadH),
                };
                return ContainerHint {
                    pad: Some(Inset::Drawn {
                        inline,
                        block: table.spacing(Spacing::RowPadV),
                        top: 0,
                    }),
                    ..hint
                };
            }
            hint
        };
        let forms = [form(false), form(true)];
        self.forms.set(Some(forms));
        // The area board takes its columns from the core's board rule (`lay_out_board`), not
        // from the grid: laid out again on an update, the grid would give it other columns.
        self.grid
            .set(forms[0].grid.filter(|_| node.kind != NodeKind::AreaBoard));
        let child = child_form(&node.layout, false);
        self.rule.set(child.compact);
        self.buttons_end.set(forms[0].buttons == Some(Align::End));
        self.folded.set(node.compact);
        self.titled.set(node.text.is_some());
        // A row stands at the least height the core declares for it (set by `lay_out`, which
        // knows the padding of the form in use).
        self.row_least.set(match child.size {
            SizeRule::AtLeast(measure) => Some(measure),
            _ => None,
        });
        self.lay_out();
    }
}
