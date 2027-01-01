// SPDX-License-Identifier: GPL-3.0-or-later
//! Flowing children into lines, stacked lines, blocks and shared rows.

use super::*;

impl<T: TranslationTable, M: Fn(&TreeNode, u32) -> Size> Solver<'_, T, M> {
    /// The flow the children of `node` go in, in this form.
    pub(in crate::toolkit::layout) fn flow(&self, node: &TreeNode) -> Flow {
        let gap = self.part_gap(node);
        Flow {
            axis: self.axis(node),
            // The gap of a status banner's look stands between its glyph, text and button along
            // the row; the lines of a stacked status banner stand the gap it declares.
            gap: if node.look == Look::StatusBanner && self.axis(node) == Axis::Vertical {
                node.layout.gap.map_or(0, |name| self.table.spacing(name))
            } else {
                gap
            },
            align: self.align(node),
            wrap: wraps(&node.layout, self.compact) && !self.is_turned(node),
            line_gap: container_hints(node, self.compact, self.drawn)
                .line_gap
                .map_or(gap, |line| line.resolve(self.table)),
            // A row of a number that stands vertical, turned at its width or declared so, stacks
            // its children like the compact form.
            shares: shares_extent(&node.layout, self.compact)
                && (self.axis(node) == Axis::Horizontal || stack_width(node, self.table).is_none()),
            grid: node.layout.grid,
            trail: node.text.is_some()
                && row_form(self.axis(node), &node.layout, None, 0) == RowForm::Trailing,
            glyph: if self.compact
                && self.child(node).compact == Compact::Stack
                && node.kind == NodeKind::Banner
                && node.symbol.is_some()
                && node.text.is_none()
            {
                self.table.metric(Measure::IconSide) + self.gap(node)
            } else {
                0
            },
            full_lines: self.compact && self.child(node).compact == Compact::Wrap,
            buttons_end: node.layout.buttons == Some(Align::End),
            equal: segments_share_line(&node.layout, node.look, self.compact),
        }
    }

    /// The runs of children that share a line. A flow that does not wrap has the one.
    pub(in crate::toolkit::layout) fn lines(
        &self,
        children: &[&TreeNode],
        sizes: &[Size],
        flow: Flow,
        width: u32,
    ) -> Vec<Range<usize>> {
        if !flow.wrap {
            return std::iter::once(0..children.len()).collect();
        }
        // `flex: 1 0 100%`: a child that spans the compact line takes one of its own. Only a
        // compact flow has full lines, and `flow_frames` runs the wide solver over cards whose
        // layout already says the form: the span is read as the compact one either way.
        // A child that runs on in the last line of the text before it takes no room of the
        // line: it stays on the text's line, inside the text.
        let runs = self.runs(children, sizes, flow.gap);
        let widths: Vec<u32> = sizes
            .iter()
            .zip(children)
            .zip(&runs)
            .map(|((size, child), run)| {
                if run.is_some() {
                    0
                } else if flow.full_lines && child_form(&child.layout, true).own_line {
                    width
                } else {
                    size.width
                }
            })
            .collect();
        flow_lines_with_breaks(
            &widths,
            width,
            |index| {
                if runs[index].is_some() {
                    0
                } else {
                    self.lead(children[index], flow.gap)
                }
            },
            |index| runs[index].is_some() || children[index].layout.keeps_with_previous,
            |index| !runs[index].is_some() && children[index].layout.can_break_before,
        )
    }

    /// Where the child at `index`, `child` big, runs on in the last line of the text before
    /// it, `text` big ([`LayoutSpec::inline_run`]): its offset from the start of that text's
    /// frame ([`inline_run`]). None when it flows as any other child.
    pub(in crate::toolkit::layout) fn run_on(
        &self,
        children: &[&TreeNode],
        index: usize,
        text: Size,
        child: Size,
        gap: u32,
    ) -> Option<(u32, u32)> {
        let node = children[index];
        let before = children[..index]
            .last()
            .filter(|_| node.layout.inline_run)?;
        // Native flows carry layout alone. The measurement identifies a text.
        let last = (self.last_line)(before, text.width)?;
        inline_run(text, last, self.lead(node, gap), child)
    }

    /// [`Self::run_on`] of every child of a flow at the sizes it takes.
    pub(in crate::toolkit::layout) fn runs(
        &self,
        children: &[&TreeNode],
        sizes: &[Size],
        gap: u32,
    ) -> Vec<Option<(u32, u32)>> {
        (0..children.len())
            .map(|index| {
                index.checked_sub(1).and_then(|before| {
                    self.run_on(children, index, sizes[before], sizes[index], gap)
                })
            })
            .collect()
    }

    /// The lines of a stacked flow: a child is a line of its own, unless it keeps with the
    /// previous one, which it then stands beside (the unit of a number in the compact form).
    pub(in crate::toolkit::layout) fn stacked_lines(children: &[&TreeNode]) -> Vec<Range<usize>> {
        let mut lines: Vec<Range<usize>> = Vec::new();
        for (index, child) in children.iter().enumerate() {
            match lines.last_mut() {
                Some(line) if child.layout.keeps_with_previous => line.end = index + 1,
                _ => lines.push(index..index + 1),
            }
        }
        lines
    }

    /// The size a flow takes when nothing but its own children bound it.
    pub(in crate::toolkit::layout) fn block(
        &self,
        children: &[&TreeNode],
        flow: Flow,
        width: u32,
    ) -> Size {
        let Flow { axis, gap, .. } = flow;
        let glyph = children.iter().position(|child| {
            matches!(
                child.kind,
                NodeKind::Group | NodeKind::Info | NodeKind::Note
            )
        });
        let sizes = self.flow_sizes(
            children,
            flow,
            Space {
                width,
                height: None,
            },
        );
        if flow.wrap {
            let mut block = Size {
                width: 0,
                height: 0,
            };
            let runs = self.runs(children, &sizes, gap);
            let lines = self.lines(children, &sizes, flow, width);
            let mut shared = sizes.clone();
            self.share_lines(children, &mut shared, &lines, flow, width);
            for (number, line) in lines.into_iter().enumerate() {
                let height = shared[line.clone()].iter().map(|size| size.height).max();
                let run = &sizes[line.clone()];
                // A child that runs on in the text before it adds nothing along the line.
                let inline = line
                    .clone()
                    .filter(|index| runs[*index].is_some())
                    .map(|index| sizes[index].width + self.lead(children[index], gap))
                    .sum::<u32>();
                let along = (run.iter().map(|size| size.width).sum::<u32>()
                    + self.gaps(&children[line], gap))
                .saturating_sub(inline);
                block.width = block.width.max(along);
                block.height += height.unwrap_or(0) + if number > 0 { flow.line_gap } else { 0 };
            }
            return block;
        }
        if axis == Axis::Vertical {
            // A child that keeps with the previous one stands beside it on its line.
            let (mut main, mut cross) = (0, 0);
            for (number, line) in Self::stacked_lines(children).into_iter().enumerate() {
                if number > 0 {
                    main += self.lead(children[line.start], gap);
                }
                let run = &sizes[line.clone()];
                main += run.iter().map(|size| size.height).max().unwrap_or(0);
                cross = cross.max(
                    run.iter().map(|size| size.width).sum::<u32>()
                        + self.gaps(&children[line.clone()], gap)
                        + if glyph.is_some_and(|index| line.contains(&index)) {
                            flow.glyph
                        } else {
                            0
                        },
                );
            }
            return axis.size(main, cross);
        }
        let main =
            sizes.iter().map(|size| axis.main(*size)).sum::<u32>() + self.gaps(children, gap);
        let cross = children
            .iter()
            .zip(&sizes)
            .map(|(child, size)| axis.cross(*size) + self.inset(child, axis))
            .max()
            .unwrap_or(0);
        axis.size(main, cross)
    }

    /// While a row is wider than its space, the widest child that can wrap and is sized by
    /// its natural width is measured again at the width its siblings leave, or at an equal
    /// share of what the children that cannot wrap leave, when that is more, so text
    /// children wrap side by side instead of one vanishing. Each child is measured again
    /// at most once.
    pub(in crate::toolkit::layout) fn share_row(
        &self,
        children: &[&TreeNode],
        naturals: &mut [Size],
        width: u32,
        gaps: u32,
    ) {
        let natural_sized = |child: &TreeNode| {
            matches!(
                size_along(child, Axis::Horizontal),
                SizeRule::Intrinsic | SizeRule::AtLeast(_) | SizeRule::AtMost(_)
            )
        };
        let from_natural = |child: &TreeNode| {
            natural_sized(child) && (child.layout.text.is_some() || !child.children.is_empty())
        };
        let candidates = children.iter().filter(|child| from_natural(child)).count();
        let mut measured = vec![false; children.len()];
        loop {
            let extents: Vec<u32> = children
                .iter()
                .zip(naturals.iter())
                .map(|(child, natural)| {
                    self.extent(
                        size_along(child, Axis::Horizontal),
                        natural.width,
                        Some(width),
                    )
                    // A Fill part reserves its content floor until siblings take their widths.
                    .unwrap_or_else(|| self.min_content(child, width))
                })
                .collect();
            let total = extents.iter().sum::<u32>() + gaps;
            if total <= width {
                return;
            }
            // A child that never gives way keeps its size; one that gives way early goes first.
            let pick = |eligible: &dyn Fn(&TreeNode) -> bool| {
                (0..children.len())
                    .filter(|index| {
                        let child = children[*index];
                        eligible(child)
                            && child.layout.give_way != GiveWay::Never
                            && !measured[*index]
                    })
                    .max_by_key(|index| {
                        (
                            give_way_priority(children[*index].layout.give_way),
                            extents[*index],
                        )
                    })
            };
            // Wrapping children give way first; only then do the other natural-width
            // children shrink to what is left, so the row stays inside its width.
            let wrapping = pick(&from_natural);
            let Some(index) = wrapping.or_else(|| pick(&natural_sized)) else {
                return;
            };
            measured[index] = true;
            if wrapping.is_none() {
                let left = width.saturating_sub(total - extents[index]);
                naturals[index] = self.natural(children[index], left);
                continue;
            }
            let left = width.saturating_sub(total - extents[index]);
            let fixed: u32 = (0..children.len())
                .filter(|index| !from_natural(children[*index]))
                .map(|index| extents[index])
                .sum();
            let share =
                width.saturating_sub(gaps + fixed) / u32::try_from(candidates).unwrap_or(1).max(1);
            naturals[index] = self.natural(children[index], left.max(share));
        }
    }
}
