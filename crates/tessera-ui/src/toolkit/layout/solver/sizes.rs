// SPDX-License-Identifier: GPL-3.0-or-later
//! The sizes of flowed children and how a line shares its space.

use super::*;

impl<T: TranslationTable, M: Fn(&TreeNode, u32) -> Size> Solver<'_, T, M> {
    /// The least width of one column of a grid of `cards` in `room`: the named `minimum` with
    /// the cards' margins, and never narrower than the widest card with its text on one line in
    /// the library's own font. A title wider than the named minimum takes a column away, as a
    /// native flow of cards lays them out at their natural width.
    pub(in crate::toolkit::layout) fn grid_track(
        &self,
        cards: &[&TreeNode],
        minimum: Measure,
        room: u32,
    ) -> u32 {
        let margin = cards.first().map_or(0, |card| self.margin(card) * 2);
        cards
            .iter()
            .map(|card| self.unfolded_text_width(card, room))
            .fold(self.table.metric(minimum).saturating_add(margin), u32::max)
    }

    /// Whether `node` holds a part that shares its extent with a part of a sibling.
    fn shares_a_part(&self, node: &TreeNode) -> bool {
        node.children
            .iter()
            .any(|part| self.shared.contains_key(&part.id))
    }

    /// The widest run of parts that `node` keeps together, `room` wide: a wrapping row gives
    /// it at least this, as `flex: 1` never goes under the least width of its content.
    fn kept_width(&self, node: &TreeNode, room: u32) -> u32 {
        let flow = self.flow(node);
        if !flow.wrap || flow.axis != Axis::Horizontal {
            return 0;
        }
        let widths: Vec<u32> = node
            .children
            .iter()
            .map(|part| self.natural(part, room).width)
            .collect();
        widest_kept_run(
            &widths,
            |index| self.lead(&node.children[index], flow.gap),
            |index| node.children[index].layout.keeps_with_previous,
        )
    }

    /// The size of each child of a flow, in order.
    pub(in crate::toolkit::layout) fn flow_sizes(
        &self,
        children: &[&TreeNode],
        flow: Flow,
        space: Space,
    ) -> Vec<Size> {
        let Flow {
            axis,
            gap,
            align,
            wrap,
            shares,
            ..
        } = flow;
        if let Some((minimum, max_columns)) = flow.grid.filter(|_| wrap && axis == Axis::Horizontal)
        {
            let minimum = self.grid_track(children, minimum, space.width);
            let columns = grid_columns(space.width, gap, minimum, max_columns, children.len());
            let width = space.width.saturating_sub(gap.saturating_mul(columns - 1)) / columns;
            return children
                .iter()
                .map(|child| {
                    let natural = self.natural(child, width);
                    Size {
                        width,
                        height: natural.height,
                    }
                })
                .collect();
        }
        // A line is as tall as its tallest child: a wrapping flow has no height to share.
        let space = if wrap {
            Space {
                height: None,
                ..space
            }
        } else {
            space
        };
        let (main_space, cross_space) = match axis {
            Axis::Horizontal => (Some(space.width), space.height),
            Axis::Vertical => (space.height, Some(space.width)),
        };
        let glyph = children.iter().position(|child| {
            matches!(
                child.kind,
                NodeKind::Group | NodeKind::Info | NodeKind::Note
            )
        });
        let mut naturals: Vec<Size> = children
            .iter()
            .enumerate()
            .map(|(index, child)| {
                let width = space
                    .width
                    .saturating_sub(if glyph == Some(index) { flow.glyph } else { 0 })
                    .saturating_sub(self.inset(child, axis));
                self.natural(child, width.min(self.width_cap(child)))
            })
            .collect();
        if axis == Axis::Horizontal && !wrap {
            self.share_row(
                children,
                &mut naturals,
                space.width,
                self.gaps(children, gap),
            );
        }
        let mains: Vec<Option<u32>> = children
            .iter()
            .zip(&naturals)
            .map(|(child, natural)| {
                // A flow whose children do not share its main extent, or whose main extent is
                // not known yet (measured, not placed), lays them out each at its own size,
                // except a `Fill` part of a wrapping row, which takes what its line leaves.
                let least = self.child(child).line_least(child.kind);
                let rule = match (size_along(child, axis), least) {
                    // A part that fills a wrapping line starts at its least; `share_line` then
                    // gives it the room its line leaves. A note would ask for its whole text.
                    (SizeRule::Fill, Some(least)) if wrap && axis == Axis::Horizontal => {
                        if child.kind == NodeKind::Note {
                            SizeRule::Metric(least)
                        } else {
                            SizeRule::AtLeast(least)
                        }
                    }
                    (SizeRule::Fill, _) if wrap && axis == Axis::Horizontal => SizeRule::Fill,
                    (SizeRule::Fill | SizeRule::Fraction(..), _)
                        if !shares || main_space.is_none() =>
                    {
                        SizeRule::Intrinsic
                    }
                    (rule, _) => rule,
                };
                let main = match rule {
                    // A least is the height of the frame the node draws, not of its slot: the
                    // margin the node keeps outside its frame comes on top of it.
                    SizeRule::AtLeast(_) => {
                        let margin = 2 * self.margin(child);
                        self.extent(rule, axis.main(*natural).saturating_sub(margin), main_space)
                            .map(|main| main + margin)
                    }
                    rule => self.extent(rule, axis.main(*natural), main_space),
                };
                match axis {
                    Axis::Horizontal => main.map(|main| main.min(self.width_cap(child))),
                    Axis::Vertical => main,
                }
            })
            .collect();

        let fixed = mains.iter().flatten().sum::<u32>() + self.gaps(children, gap);
        let room = main_space.map_or(0, |space| space.saturating_sub(fixed));
        let parts = mains.iter().filter(|main| main.is_none()).count() as u64;
        // Where part `at` starts in the room: less than a pixel before its exact place, and the
        // parts together are the whole room.
        let start = |at: u64| (u64::from(room) * at / parts) as u32;
        let mut done = 0;

        children
            .iter()
            .zip(naturals.iter().zip(&mains))
            .enumerate()
            .map(|(index, (child, (natural, main)))| {
                let mut part = None;
                let main = main.unwrap_or_else(|| {
                    let take = start(done + 1) - start(done);
                    done += 1;
                    // Too narrow for a run it keeps together: its own width, so the line breaks.
                    if wrap
                        && axis == Axis::Horizontal
                        && self.kept_width(child, space.width) > take
                    {
                        return natural.width;
                    }
                    part = Some(take);
                    take
                });
                // A part wraps its own children at the room it takes, not at the whole width:
                // its height is the one it has once placed. The part another child shares its
                // height with can wrap at that room even when this one does not.
                let wrapped;
                let natural = match part {
                    Some(room)
                        if axis == Axis::Horizontal
                            && (natural.width > room || self.shares_a_part(child)) =>
                    {
                        wrapped = self.natural(child, room);
                        &wrapped
                    }
                    _ => natural,
                };
                // A child that keeps with the previous one in a stack stands beside it at its
                // own width.
                let beside = axis == Axis::Vertical && child.layout.keeps_with_previous;
                // A group drawn as one segmented control is as wide as its segments (`.segc`),
                // never the width of the flow that holds it, unless they share the line; a button
                // keeps its own width in a stretching flow (`.page-head { align-items: flex-start }`,
                // narrow `.ctl`).
                // A box of a named width (the box of a number in a stacked row) keeps that
                // width across a stack, as `realize` pins it.
                let named = named_across(child, axis).map(|measure| self.table.metric(measure));
                let stretches = space.height.is_some()
                    && (!matches!(child.look, Look::Segmented | Look::Levels)
                        || segments_share_line(&child.layout, child.look, self.compact))
                    && !beside
                    && named.is_none()
                    && stretches_across(align, axis, child.kind, self.child(child).span);
                let cross = match cross_space {
                    _ if let Some(named) = named => named,
                    Some(cross_space) if stretches => cross_space
                        .saturating_sub(if glyph == Some(index) { flow.glyph } else { 0 })
                        .saturating_sub(self.inset(child, axis)),
                    _ => axis.cross(*natural),
                };
                let cross = match axis {
                    Axis::Vertical => cross.min(space.width).min(self.width_cap(child)),
                    Axis::Horizontal => cross,
                };
                axis.size(main, cross)
            })
            .collect()
    }

    /// Gives each of the `lines` of a wrapping flow the room it has ([`Self::share_line`]). A note
    /// that fills its line is as tall as its text at the width it gets there.
    pub(in crate::toolkit::layout) fn share_lines(
        &self,
        children: &[&TreeNode],
        sizes: &mut [Size],
        lines: &[Range<usize>],
        flow: Flow,
        room: u32,
    ) {
        // A grid's short last line keeps the column width its cards were measured at.
        let full = lines.first().map_or(0, ExactSizeIterator::len);
        let breakable_kept = children.iter().any(|child| child.layout.can_break_before);
        for line in lines
            .iter()
            .filter(|line| flow.grid.is_none() || line.len() == full)
        {
            if flow.equal {
                share_segments(&mut sizes[line.clone()], room, flow.gap);
                continue;
            }
            self.share_line(
                &children[line.clone()],
                &mut sizes[line.clone()],
                room,
                flow.gap,
                breakable_kept,
            );
        }
        for (child, size) in children.iter().zip(sizes) {
            if child.kind == NodeKind::Note && self.child(child).line_least(child.kind).is_some() {
                size.height = self.natural(child, size.width).height;
            }
        }
    }

    /// A line of area cards shares its room out equally, as `repeat(auto-fit, minmax(least, 1fr))`
    /// does: each card is as wide as the others, and the line fills the room it has. Any other
    /// line gives what its children leave to its parts (`SizeRule::Fill`, `flex: 1` in a wrapping
    /// line such as `.app-line`), in equal shares.
    pub(in crate::toolkit::layout) fn share_line(
        &self,
        line: &[&TreeNode],
        sizes: &mut [Size],
        room: u32,
        gap: u32,
        breakable_kept: bool,
    ) {
        let shared =
            |child: &&TreeNode| child.layout.size == SizeRule::AtLeast(Measure::AreaCardMinWidth);
        if line.is_empty() {
            return;
        }
        if !line.iter().all(shared) {
            let part = |at: &usize| line[*at].layout.size == SizeRule::Fill;
            let used = sizes.iter().map(|size| size.width).sum::<u32>() + self.gaps(line, gap);
            if breakable_kept
                && used > room
                && line
                    .iter()
                    .skip(1)
                    .any(|child| child.layout.keeps_with_previous)
            {
                let mut remaining = room.saturating_sub(self.gaps(line, gap));
                let mut total = sizes.iter().map(|size| size.width).sum::<u32>();
                for size in sizes.iter_mut() {
                    let width = size.width;
                    let share = if total == 0 {
                        0
                    } else {
                        u32::try_from(u64::from(remaining) * u64::from(width) / u64::from(total))
                            .unwrap_or(remaining)
                    };
                    size.width = share;
                    remaining -= share;
                    total -= width;
                }
            }
            let left = room.saturating_sub(used);
            let count = u32::try_from((0..line.len()).filter(part).count()).unwrap_or(u32::MAX);
            let each = left.checked_div(count).unwrap_or(0);
            for at in (0..line.len()).filter(part) {
                sizes[at].width += each;
            }
            // The whole pixels the equal share leaves go to the last part, so the line fills.
            if let Some(last) = (0..line.len()).rfind(part) {
                sizes[last].width += left - each * count;
            }
            return;
        }
        let count = u32::try_from(line.len()).unwrap_or(u32::MAX);
        let total = room.saturating_sub(self.gaps(line, gap));
        let each = total / count;
        for size in sizes.iter_mut() {
            size.width = each;
        }
        // The whole pixels the equal share leaves go to the last card, so the line fills the room.
        if let Some(last) = sizes.last_mut() {
            last.width += total - each * count;
        }
    }
}

/// Gives the segments of a line of `room` their equal widths ([`segment_widths`]).
pub(super) fn share_segments(sizes: &mut [Size], room: u32, gap: u32) {
    let px = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
    let own: Vec<i32> = sizes.iter().map(|size| px(size.width)).collect();
    for (size, width) in sizes
        .iter_mut()
        .zip(segment_widths(&own, px(room), px(gap)))
    {
        size.width = u32::try_from(width).unwrap_or(0);
    }
}
