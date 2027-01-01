// SPDX-License-Identifier: GPL-3.0-or-later
//! Titled rows: the title line, band, width and the description split.

use super::*;

impl<T: TranslationTable, M: Fn(&TreeNode, u32) -> Size> Solver<'_, T, M> {
    /// Whether `node` is a row that draws its own text before the parts it holds.
    pub(in crate::toolkit::layout) fn titled_row(&self, node: &TreeNode) -> bool {
        (node.kind == NodeKind::ListRow
            || (node.kind == NodeKind::Group && self.container(node).trail))
            && node.text.is_some()
            && node
                .children
                .iter()
                .any(|child| child.layout.region != Region::Overlay)
    }

    /// The height of the line of the own text of `node`: the role it names, body text where
    /// it names none, as the library draws it.
    pub(in crate::toolkit::layout) fn title_line(&self, node: &TreeNode) -> u32 {
        let role = match node.layout.text {
            Some(role) => role,
            None if node.text.is_some() => Text::Body,
            None => return 0,
        };
        self.table.text(role)
    }

    /// The height of the title of the titled row `node`, `room` wide inside its padding. On one
    /// line the title takes what its trailing parts leave (never less than its own floor) and
    /// wraps in it; a row stacked on its title has the whole room. The line of the role is the
    /// least. The library draws the lines; the core measures them once, here.
    pub(in crate::toolkit::layout) fn title_height(&self, node: &TreeNode, room: u32) -> u32 {
        let line = self.title_line(node);
        if !self.titled_row(node) {
            return line;
        }
        // A trailing group's title keeps no floor (it can leave none): it stays one line, as
        // tall as the library draws it (a bolder heading may stand taller than its role's line).
        let width = if node.kind != NodeKind::ListRow {
            room
        } else if self.axis(node) == Axis::Horizontal {
            let lead = self.title_width(node, room).min(room);
            let sections = self.sections(node);
            let (_, parts) = self.split_description(node, &sections.content);
            let beside = self.block(&parts, self.flow(node), room - lead).width;
            let gap = if parts.is_empty() { 0 } else { self.gap(node) };
            (room - beside.min(room - lead))
                .saturating_sub(gap)
                .max(lead.saturating_sub(self.gap(node)))
        } else {
            room
        };
        // The run carries a title id of its own: with the row's id it would stand in the
        // reference's whole row box instead of the title's own words.
        let mut run = TreeNode::new(node.id.child("title"), node.kind);
        run.look = node.look;
        run.layout.text = node.layout.text;
        run.layout.weight = node.layout.weight;
        run.layout.lines = node.layout.lines;
        // The library measures the words it is given: the title's own text, not an empty node.
        run.text.clone_from(&node.text);
        (self.measure)(&run, width.max(1))
            .height
            .saturating_sub(2 * self.pad(node).block)
            .max(line)
    }

    /// Whether `node` draws its own title as a line above the children it holds, in a column:
    /// a banner that says its title over the line under it, and a radio that holds the help
    /// line under its title. The line is the node's text role, body text where it names none.
    pub(in crate::toolkit::layout) fn heads_a_column(&self, node: &TreeNode) -> bool {
        matches!(node.kind, NodeKind::Banner | NodeKind::Radio)
            && node.text.is_some()
            && self.axis(node) == Axis::Vertical
            && node
                .children
                .iter()
                .any(|child| child.layout.region != Region::Overlay)
    }

    /// The band above the children of a titled group, where the group draws its title: the
    /// native group reserves it inside its own frame. A titled row that has turned vertical
    /// draws its title on a line of its own above its parts, with its gap under it, and so
    /// does a node that heads a column.
    pub(in crate::toolkit::layout) fn title_band(&self, node: &TreeNode, room: u32) -> u32 {
        if node.kind == NodeKind::Fold {
            // The header is the library's own row, as `FoldHeader` declares it: the name line
            // between its block pads. An open fold's body stands under it; a closed fold has no
            // body and stays the row `LayoutSpec::of` sizes.
            match node.layout.header.filter(|_| body_shown(node)) {
                // As tall as the closed row: its least height, or the name line between the pads.
                Some(header) => (2 * self.table.spacing(header.pad_block)
                    + self.table.text(Text::Body))
                .max(self.table.metric(Measure::MinRowHeight)),
                None => 0,
            }
        } else if node.kind == NodeKind::Group && node.text.is_some() && !self.container(node).trail
        {
            // A flush first child keeps no margin to stand away from the title: the band
            // holds the heading gap instead; any other first child its placed lead
            // (`space_before`).
            self.table.metric(Measure::GroupTitleBand)
                + match node.children.first() {
                    Some(child) if child.layout.flush => self.table.spacing(Spacing::Heading),
                    Some(_) => placed_layout(node, 0, self.compact)
                        .lead
                        .map_or(0, |name| self.table.spacing(name)),
                    None => 0,
                }
        } else if self.titled_row(node) && self.axis(node) == Axis::Vertical {
            // `.row.stack`: the parts stand the row's title gap, or a stacked gap, under the
            // title; a description first stands the row-description gap under it (`.copy>p`). In
            // the compact form, and in a row turned at its width, the parts stand the gap of the
            // row under the title.
            let described = node
                .children
                .iter()
                .find(|child| shown(child, self.compact))
                .is_some_and(|child| describes_row(&node.id, &child.id, child.kind));
            let gap = match node.layout.title_gap {
                Some(gap) => self.table.spacing(gap),
                None if described => self.table.spacing(Spacing::RowDescription),
                None if self.compact || self.is_turned(node) => self.part_gap(node),
                None => self.table.spacing(Spacing::Stacked),
            };
            self.title_height(node, room) + gap
        } else if self.heads_a_column(node) {
            self.table.text(node.layout.text.unwrap_or(Text::Body))
                + node
                    .children
                    .first()
                    .and_then(|child| child.layout.lead)
                    .map_or(0, |lead| self.table.spacing(lead))
        } else {
            0
        }
    }

    /// The content of a titled row on one line, apart: its description, which sits under the
    /// title, and its parts, which trail. Any other node has no description apart.
    pub(in crate::toolkit::layout) fn split_description<'n>(
        &self,
        node: &TreeNode,
        content: &[&'n TreeNode],
    ) -> (Vec<&'n TreeNode>, Vec<&'n TreeNode>) {
        if !self.titled_row(node) || self.axis(node) != Axis::Horizontal {
            return (Vec::new(), content.to_vec());
        }
        content
            .iter()
            .partition(|child| describes_row(&node.id, &child.id, child.kind))
    }

    /// The text column of a titled row on one line, `room` wide before its parts: the line of
    /// the title, then the description. It takes what the parts leave, never less than the
    /// room of the title. No description: no column.
    pub(in crate::toolkit::layout) fn text_column(
        &self,
        node: &TreeNode,
        description: &[&TreeNode],
        parts: &[&TreeNode],
        room: u32,
    ) -> Size {
        if description.is_empty() {
            return Size {
                width: 0,
                height: 0,
            };
        }
        let lead = self.title_width(node, room).min(room);
        let flow = self.flow(node);
        let beside = self.block(parts, flow, room - lead).width;
        let gap = if parts.is_empty() { 0 } else { flow.gap };
        // Where the parts start: trailing ones at the end of the row, never before the room of
        // the title; wrapped ones that need more than one line, which have no trail, right
        // after it. The column stops a gap short of them and keeps the room of the title where
        // they leave less.
        let start = if parts.is_empty() {
            room
        } else if flow.wrap && !self.on_one_line(parts, flow, room - lead) {
            lead
        } else {
            room - beside.min(room - lead)
        };
        let width = start.saturating_sub(gap).max(lead);
        let below = self.block(description, Flow::band(Axis::Vertical, 0), width);
        Size {
            width,
            height: self.title_height(node, room)
                + self.table.spacing(Spacing::RowDescription)
                + below.height,
        }
    }

    /// Whether `parts`, `width` wide, go on one line: a row whose parts wrap still keeps them
    /// at its end, as a row that does not wrap, while they fit beside its title.
    pub(in crate::toolkit::layout) fn on_one_line(
        &self,
        parts: &[&TreeNode],
        flow: Flow,
        width: u32,
    ) -> bool {
        let sizes = self.flow_sizes(
            parts,
            flow,
            Space {
                width,
                height: None,
            },
        );
        self.lines(parts, &sizes, flow, width).len() <= 1
    }

    /// The width before the parts of a row on one line, where the row draws its title: the
    /// title column and the gap after it in a row with [`Columns`]; else, in a titled row, the
    /// title gives way to its parts, normally keeping `MinTextWidth`. In the compact form it
    /// wraps in what they leave. The gap stands after it; a banner's glyph and gap lead its title.
    /// `room` is the width inside the padding.
    pub(in crate::toolkit::layout) fn title_width(&self, node: &TreeNode, room: u32) -> u32 {
        if node.kind == NodeKind::Banner
            && node.symbol.is_some()
            && (self.axis(node) == Axis::Horizontal || self.heads_a_column(node))
        {
            return self.table.metric(Measure::IconSide) + self.gap(node);
        }
        if self.axis(node) != Axis::Horizontal {
            return 0;
        }
        match self.container(node).columns {
            Some(columns) => {
                let sections = self.sections(node);
                let (_, parts) = self.split_description(node, &sections.content);
                let gap = self.gap(node);
                let parts = u32::try_from(parts.len()).unwrap_or(u32::MAX);
                columns.title_width(room, parts, gap) + gap
            }
            // A group's title is a name, not a label column: it takes what its parts leave
            // and keeps no floor, so a pill beside it is never squeezed under its text.
            None if self.titled_row(node) && node.kind == NodeKind::Group => self.gap(node),
            // A flex item shrinks down to its min-content: the longest word of the title.
            // In the narrow form the title shrinks to what its controls leave (a flex item), so
            // they stay on one line beside a title that wraps.
            None if self.titled_row(node) && self.compact => self.gap(node),
            None if self.titled_row(node) => {
                let gap = self.gap(node);
                let sections = self.sections(node);
                let (_, parts) = self.split_description(node, &sections.content);
                let minimum = self.table.metric(Measure::MinTextWidth) + gap;
                if parts
                    .iter()
                    .any(|part| value_box_width(part.kind, &part.layout).is_some())
                    && parts.iter().any(|part| part.layout.keeps_with_previous)
                {
                    let parts_width = self.block(&parts, self.flow(node), room).width;
                    minimum.min(room.saturating_sub(parts_width))
                } else {
                    minimum
                }
            }
            None => 0,
        }
    }
}
