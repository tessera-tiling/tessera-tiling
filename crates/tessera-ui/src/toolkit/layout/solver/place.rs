// SPDX-License-Identifier: GPL-3.0-or-later
//! Placing children: flows, centering and overlays.

use super::*;

impl<T: TranslationTable, M: Fn(&TreeNode, u32) -> Size> Solver<'_, T, M> {
    pub(in crate::toolkit::layout) fn place(
        &self,
        node: &TreeNode,
        rect: Rect,
        frames: &mut Vec<Frame>,
    ) {
        if self.turns(node, rect.width.saturating_sub(2 * self.margin(node))) {
            return self.turning(node).place(node, rect, frames);
        }
        if self.folds(node, rect.width.saturating_sub(2 * self.margin(node))) {
            return self.folding().place(node, rect, frames);
        }
        let rect = rect.inset(self.margin(node));
        frames.push(Frame {
            id: node.id.clone(),
            rect,
        });
        if node.children.is_empty() || self.table.one_control(node.look) {
            return;
        }
        let sections = self.sections(node);
        let mut padded = rect.inset_by(self.pad(node));
        // What stands before the title of a row (the picture of a Mouse option) takes the start
        // of the line, centred on its height; the title, its description and the parts take
        // what it leaves.
        let titled = self.titled_row(node) && self.axis(node) == Axis::Horizontal;
        let (before, after): (Vec<&TreeNode>, Vec<&TreeNode>) = if titled {
            sections
                .content
                .iter()
                .partition(|child| child.layout.before_title)
        } else {
            (Vec::new(), sections.content.clone())
        };
        if !before.is_empty() {
            let flow = Flow {
                align: Align::Center,
                ..Flow::band(Axis::Horizontal, self.gap(node))
            };
            let width = self
                .block(&before, flow, padded.width)
                .width
                .min(padded.width);
            self.place_flow(&before, Rect { width, ..padded }, flow, frames);
            let taken = (width + self.gap(node)).min(padded.width);
            padded.x += taken;
            padded.width -= taken;
        }
        let band = self.title_band(node, padded.width).min(padded.height);
        let lead = self.title_width(node, padded.width).min(padded.width);
        let inner = Rect {
            x: padded.x + lead,
            y: padded.y + band,
            width: padded.width - lead,
            height: padded.height - band,
        };
        let chrome = self.chrome(node, &sections, inner.width);

        let header = Rect {
            height: chrome.header.height.min(inner.height),
            ..inner
        };
        let footer_height = chrome.footer.height.min(inner.height - header.height);
        let footer = Rect {
            y: inner.bottom() - footer_height,
            height: footer_height,
            ..inner
        };
        let middle_top = (header.bottom() + chrome.header_gap).min(footer.y);
        let middle = Rect {
            y: middle_top,
            height: footer.y - middle_top,
            ..inner
        };
        let sidebar = Rect {
            width: chrome.sidebar.width.min(middle.width),
            ..middle
        };
        let content = Rect {
            x: middle.x + sidebar.width,
            width: middle.width - sidebar.width,
            ..middle
        };

        let gap = self.gap(node);
        self.place_flow(
            &sections.header,
            header,
            Flow::band(Axis::Vertical, gap),
            frames,
        );
        self.place_flow(
            &sections.footer,
            footer,
            Flow::band(Axis::Vertical, gap),
            frames,
        );
        self.place_flow(
            &sections.sidebar,
            sidebar,
            Flow::band(Axis::Horizontal, 0),
            frames,
        );
        let (description, parts) = self.split_description(node, &after);
        let column = self.text_column(node, &description, &parts, padded.width);
        if !description.is_empty() {
            // The two lines of text are one block, centred on the height of the row; the
            // description is the second line.
            let line = (self.title_height(node, padded.width)
                + self.table.spacing(Spacing::RowDescription))
            .min(column.height);
            let under = Rect {
                x: padded.x,
                y: padded.y + padded.height.saturating_sub(column.height) / 2 + line,
                width: column.width,
                height: column.height - line,
            };
            self.place_flow(&description, under, Flow::band(Axis::Vertical, 0), frames);
        }
        self.place_flow(&parts, content, self.flow(node), frames);
        for overlay in &sections.overlay {
            self.place_overlay(overlay, rect, frames);
        }
    }

    pub(in crate::toolkit::layout) fn place_flow(
        &self,
        children: &[&TreeNode],
        rect: Rect,
        flow: Flow,
        frames: &mut Vec<Frame>,
    ) {
        let Flow {
            axis,
            gap,
            align,
            trail,
            ..
        } = flow;
        let glyph = children.iter().position(|child| {
            matches!(
                child.kind,
                NodeKind::Group | NodeKind::Info | NodeKind::Note
            )
        });
        let mut sizes = self.flow_sizes(
            children,
            flow,
            Space {
                width: rect.width,
                height: Some(rect.height),
            },
        );
        // Without a wrap the children are one line across the whole rect. A titled row whose
        // wrapped parts all fit on one line is that line: the parts trail and centre, as in a
        // row that does not wrap.
        let lines = self.lines(children, &sizes, flow, rect.width);
        if flow.wrap && axis == Axis::Horizontal {
            // A grid's short last line keeps the column width its cards were measured at.
            let full = lines.first().map_or(0, ExactSizeIterator::len);
            let breakable_kept = children.iter().any(|child| child.layout.can_break_before);
            for line in lines
                .iter()
                .filter(|line| flow.grid.is_none() || line.len() == full)
            {
                if flow.equal {
                    share_segments(&mut sizes[line.clone()], rect.width, gap);
                    continue;
                }
                self.share_line(
                    &children[line.clone()],
                    &mut sizes[line.clone()],
                    rect.width,
                    gap,
                    breakable_kept,
                );
            }
        }
        let one_line = !flow.wrap || (trail && lines.len() == 1);
        let mut across = 0;
        let mut last = rect;
        for line in lines {
            let cross_space = if one_line {
                axis.cross(Size {
                    width: rect.width,
                    height: rect.height,
                })
            } else {
                sizes[line.clone()]
                    .iter()
                    .map(|size| axis.cross(*size))
                    .max()
                    .unwrap_or(0)
            };
            // A titled row trails, so its title keeps the lead.
            let mut cursor = if trail && one_line && axis == Axis::Horizontal {
                rect.width.saturating_sub(
                    sizes.iter().map(|size| axis.main(*size)).sum::<u32>()
                        + self.gaps(children, gap),
                )
            } else {
                0
            };
            for index in line.clone() {
                let child = children[index];
                let mut size = sizes[index];
                // A child that runs on in the last line of the text before it stands there,
                // inside the text's frame, and takes nothing of the line.
                if flow.wrap
                    && index > line.start
                    && let Some((dx, dy)) = self.run_on(
                        children,
                        index,
                        Size {
                            width: last.width,
                            height: last.height,
                        },
                        size,
                        gap,
                    )
                {
                    self.place(
                        child,
                        Rect {
                            x: last.x + dx,
                            y: last.y + dy,
                            width: size.width,
                            height: size.height,
                        },
                        frames,
                    );
                    continue;
                }
                // In a stack, a child that keeps with the previous one shares its line.
                let beside = (axis == Axis::Vertical
                    && index > line.start
                    && child.layout.keeps_with_previous)
                    .then_some(last);
                if index > line.start && beside.is_none() {
                    cursor += self.lead(child, gap);
                }
                // The buttons that end the line stand against its end, as the one run they make.
                if flow.buttons_end
                    && one_line
                    && axis == Axis::Horizontal
                    && child.kind == NodeKind::Button
                    && children[..index]
                        .iter()
                        .all(|before| before.kind != NodeKind::Button)
                {
                    let run: u32 = (index..line.end)
                        .map(|at| {
                            sizes[at].width
                                + if at > index {
                                    self.lead(children[at], gap)
                                } else {
                                    0
                                }
                        })
                        .sum();
                    cursor = cursor.max(rect.width.saturating_sub(run));
                }
                if flow.wrap
                    && !one_line
                    && stretches_across(align, axis, child.kind, self.child(child).span)
                {
                    size = axis.size(axis.main(size), cross_space);
                }
                let cross = axis.cross(size);
                let offset = if child.layout.centered {
                    cross_space.saturating_sub(cross) / 2
                } else if self.child(child).span == Span::Full {
                    0
                } else {
                    match align {
                        Align::Start | Align::Stretch => 0,
                        Align::Center => cross_space.saturating_sub(cross) / 2,
                        Align::End => cross_space.saturating_sub(cross),
                    }
                };
                // A sticky child keeps to the end of the flow while the siblings before it
                // scroll past (`position: sticky; bottom: 0`): where it falls inside, it stays.
                let room = axis.main(Size {
                    width: rect.width,
                    height: rect.height,
                });
                let main = if child.layout.sticky {
                    cursor.min(room.saturating_sub(axis.main(size)))
                } else {
                    cursor
                };
                let (x, y) = match (beside, axis) {
                    (Some(last), _) => (
                        last.right() + self.lead(child, gap),
                        last.y + last.height.saturating_sub(size.height) / 2,
                    ),
                    (None, Axis::Horizontal) => (
                        rect.x
                            + main
                            + if child.layout.centered {
                                self.centering(children, &sizes, gap, rect.width)
                            } else {
                                0
                            },
                        rect.y + across + offset,
                    ),
                    (None, Axis::Vertical) => (
                        rect.x
                            + offset
                            + if glyph == Some(index) { flow.glyph } else { 0 }
                            + self.inset(child, axis),
                        rect.y + main,
                    ),
                };
                let x = x.min(rect.right());
                // The children that keep with this one stand after it on its line: it gives up
                // the room they take, however many they are.
                let after = if axis == Axis::Vertical {
                    (index + 1..line.end)
                        .take_while(|next| children[*next].layout.keeps_with_previous)
                        .map(|next| self.lead(children[next], gap) + sizes[next].width)
                        .sum::<u32>()
                } else {
                    0
                };
                let framed = Rect {
                    x,
                    y,
                    width: size.width.min((rect.right() - x).saturating_sub(after)),
                    height: size.height,
                };
                self.place(child, framed, frames);
                // The line grows by what the child is taller than the one it stands beside.
                cursor += match beside {
                    Some(last) => size.height.saturating_sub(last.height),
                    None => axis.main(size),
                };
                last = framed;
            }
            across += cross_space + flow.line_gap;
        }
    }

    /// Half the room a horizontal row leaves: a `centered` child capped by `max_width` (a page
    /// column) sits in the middle of the row it shares with the sidebar.
    pub(in crate::toolkit::layout) fn centering(
        &self,
        children: &[&TreeNode],
        sizes: &[Size],
        gap: u32,
        room: u32,
    ) -> u32 {
        let used = sizes.iter().map(|size| size.width).sum::<u32>() + self.gaps(children, gap);
        room.saturating_sub(used) / 2
    }

    pub(in crate::toolkit::layout) fn place_overlay(
        &self,
        node: &TreeNode,
        over: Rect,
        frames: &mut Vec<Frame>,
    ) {
        let natural = self.natural(node, over.width);
        let width = self
            .extent(node.layout.size, natural.width, Some(over.width))
            .unwrap_or(over.width)
            .min(over.width);
        // Taller than the area: as tall as it, and what no longer fits scrolls in the peer.
        let height = self.natural(node, width).height.min(over.height);
        let rect = Rect {
            x: over.x + (over.width - width) / 2,
            y: over.y + over.height.saturating_sub(height) / 2,
            width,
            height,
        };
        self.place(node, rect, frames);
    }
}
