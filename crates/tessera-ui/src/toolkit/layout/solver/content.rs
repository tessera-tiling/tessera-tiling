// SPDX-License-Identifier: GPL-3.0-or-later
//! Content sizes: margins, width caps, minimum and natural content, chrome.

use super::*;

impl<T: TranslationTable, M: Fn(&TreeNode, u32) -> Size> Solver<'_, T, M> {
    /// The margin between a card, a group drawn on the card surface or a failure strip and the
    /// room its container gives it: outside the frame, so the frame is inset by it.
    pub(in crate::toolkit::layout) fn margin(&self, node: &TreeNode) -> u32 {
        margin_of(node, self.drawn)
    }

    /// The widest `node` grows: the width its `max_width` names or its preview is capped at,
    /// whichever is less, or no limit.
    pub(in crate::toolkit::layout) fn width_cap(&self, node: &TreeNode) -> u32 {
        let named = self
            .child(node)
            .max_width
            // The width names the column inside the padding (`.page { max-width: 760px; padding:
            // 0 28px }` holds a 704 px column): the padding stands outside it.
            .map_or(u32::MAX, |width| {
                width.saturating_add(self.pad(node).inline())
            });
        let picture = node
            .preview
            .and_then(|frame| frame.cap_width)
            // A cap is a width in logical pixels; the cast saturates at the ends of `u32`.
            .map_or(u32::MAX, |cap| cap.round() as u32);
        named.min(picture)
    }

    /// The least width `node` needs to show its content without breaking it: the widest unit it
    /// cannot wrap below. A leaf's line of text cannot break below its own width; a stack that
    /// wraps needs only its widest part, while a row that holds its parts on one line needs all
    /// of them. This is the floor `share_row` reserves for a `Fill` part before it lets that
    /// part's siblings shrink: a filling child offers no width of its own (`extent` is none), so
    /// without a floor the fit check sees it as free and hands it nothing, starving the one-line
    /// text inside it.
    pub(in crate::toolkit::layout) fn min_content(&self, node: &TreeNode, room: u32) -> u32 {
        let margin = self.margin(node);
        self.min_content_inside(node, room.saturating_sub(2 * margin)) + 2 * margin
    }

    /// What a library measures of a leaf in `room`, after the sign of a reason ([`sign_room`]).
    fn leaf(&self, node: &TreeNode, room: u32) -> Size {
        let sign = sign_room(node.kind, node.symbol, self.table);
        let words = (self.measure)(node, room.saturating_sub(sign));
        if sign == 0 {
            return words;
        }
        Size {
            width: words.width + sign,
            height: words.height.max(self.table.metric(Measure::IconSide)),
        }
    }

    pub(in crate::toolkit::layout) fn min_content_inside(&self, node: &TreeNode, room: u32) -> u32 {
        let visible: Vec<&TreeNode> = node
            .children
            .iter()
            .filter(|child| child.layout.region != Region::Overlay)
            .collect();
        if self.table.one_control(node.look) || visible.is_empty() {
            // A leaf's floor is the least width its content truly cannot go below. A leaf whose
            // width is fixed -- a label the measure returns at the same width whatever the room
            // -- cannot break at all, so its floor is that width. A leaf that reflows shrinks with
            // the room and can fold below its one-line width, so it sets no floor beyond what it
            // takes at the narrowest room. Compare the height when free to sit on one line with
            // the height in the room offered: greater means it already wraps, folding to its
            // widest word, and sets no floor. Otherwise reserve `measure` at the smallest room,
            // which is the fixed width for a fixed leaf and near nothing for a reflowing one.
            let one_line = self.leaf(node, room.max(1 << 20)).height;
            if self.leaf(node, room).height > one_line {
                return 0;
            }
            return self.leaf(node, 1).width;
        }
        let pads = self.pad(node).inline();
        let inner = room.saturating_sub(pads);
        let flow = self.flow(node);
        let least = if flow.wrap || flow.axis == Axis::Vertical {
            // Parts that stack or wrap take turns on a line: only the widest sets the floor.
            visible
                .iter()
                .map(|child| self.min_content(child, inner))
                .max()
                .unwrap_or(0)
        } else {
            // Parts that share a line all need room on it.
            visible
                .iter()
                .map(|child| self.min_content(child, inner))
                .sum::<u32>()
                + self.gaps(&visible, flow.gap)
        };
        least + pads
    }

    /// The width a node takes with none of its text folding, margin included: its texts on one
    /// line in the room, and the insets and gaps around them. A part with no text of its own
    /// (a picture, a bar, a control) and a text cut to its lines add nothing beyond their
    /// container's insets.
    pub(in crate::toolkit::layout) fn unfolded_text_width(
        &self,
        node: &TreeNode,
        room: u32,
    ) -> u32 {
        let margin = self.margin(node);
        let inner = room.saturating_sub(2 * margin);
        let visible: Vec<&TreeNode> = node
            .children
            .iter()
            .filter(|child| child.layout.region != Region::Overlay)
            .collect();
        let width = if self.table.one_control(node.look) || visible.is_empty() {
            if node.layout.text.is_some() && node.layout.lines.is_none() {
                self.leaf(node, inner).width
            } else {
                0
            }
        } else {
            let pads = self.pad(node).inline();
            let inner = inner.saturating_sub(pads);
            let flow = self.flow(node);
            let parts = visible
                .iter()
                .map(|child| self.unfolded_text_width(child, inner));
            let least = if flow.wrap || flow.axis == Axis::Vertical {
                parts.max().unwrap_or(0)
            } else {
                parts.sum::<u32>() + self.gaps(&visible, flow.gap)
            };
            least + pads
        };
        (width + 2 * margin).min(room)
    }

    /// The size of a node that nothing around it decides, margin included. A node that shares
    /// an extent takes the largest of its peers along it.
    pub(in crate::toolkit::layout) fn natural(&self, node: &TreeNode, width: u32) -> Size {
        let own = self.own_natural(node, width);
        match (node.layout.shared_extent, self.shared.get(&node.id)) {
            (Some(extent), Some(peers)) => peers.iter().fold(own, |size, peer| {
                extent.widen(size, self.own_natural(peer, width))
            }),
            _ => own,
        }
    }

    fn own_natural(&self, node: &TreeNode, width: u32) -> Size {
        let margin = self.margin(node);
        let size = self.content_size(node, width.saturating_sub(2 * margin));
        Size {
            width: (size.width + 2 * margin).min(width),
            height: size.height + 2 * margin,
        }
    }

    pub(in crate::toolkit::layout) fn content_size(&self, node: &TreeNode, width: u32) -> Size {
        if self.turns(node, width) {
            return self.turning(node).content_size(node, width);
        }
        if self.folds(node, width) {
            return self.folding().content_size(node, width);
        }
        // A row picture is its grid: a library that sizes an image by the room it is offered
        // would otherwise let it take the line and leave no width for the text beside it.
        if let Some(grid) = node
            .diagram
            .as_ref()
            .filter(|_| node.kind == NodeKind::Diagram)
        {
            return Size {
                width: u32::try_from(grid.width).unwrap_or(0).min(width),
                height: u32::try_from(grid.height).unwrap_or(0),
            };
        }
        // A pill or a key cap measures its control with its scaled text and padding; the unscaled
        // text role is not a minimum for that control.
        let text_least = if matches!(node.look, Look::Tag(_) | Look::Here | Look::Keycap) {
            0
        } else if self.titled_row(node) {
            // A titled row draws its own name on a line beside its parts: the role it
            // names, body text where it names none, as the library draws it.
            self.title_line(node)
        } else {
            node.layout.text.map_or(0, |text| self.table.text(text))
        };
        // A table answers "no cap" with `u32::MAX`; as a minimum it must stay summable, so the
        // frame comes out oversized (an invariant violation) instead of overflowing its parent.
        let least = text_least.max(
            self.child(node)
                .min_height
                .unwrap_or(0)
                .min(u32::from(u16::MAX)),
        );
        // A knob line is its title over the control, across the width (`.knob-row`).
        if node.kind == NodeKind::Number && node.look == Look::KnobLine {
            let measured = self.leaf(node, width);
            return Size {
                width,
                height: self.table.text(node.layout.text.unwrap_or(Text::Body))
                    + self.table.spacing(Spacing::Help)
                    + measured.height.max(least),
            };
        }
        if self.table.one_control(node.look)
            || node
                .children
                .iter()
                .all(|child| child.layout.region == Region::Overlay)
        {
            let measured = self.leaf(node, width);
            return Size {
                width: measured.width.min(width),
                height: measured.height.max(least),
            };
        }
        let pads = self.pad(node);
        let lead = self.title_width(node, width.saturating_sub(pads.inline()));
        let inner_width = width.saturating_sub(pads.inline() + lead);
        let sections = self.sections(node);
        let chrome = self.chrome(node, &sections, inner_width);
        let (description, parts) = self.split_description(node, &sections.content);
        let content = self.block(
            &parts,
            self.flow(node),
            inner_width.saturating_sub(chrome.sidebar.width),
        );
        let column = self.text_column(
            node,
            &description,
            &parts,
            width.saturating_sub(pads.inline()),
        );
        let middle_width = chrome.sidebar.width + content.width;
        let title = if self.titled_row(node) && self.axis(node) == Axis::Horizontal {
            self.title_height(node, width.saturating_sub(pads.inline()))
        } else {
            0
        };
        let middle_height = chrome
            .sidebar
            .height
            .max(content.height)
            .max(column.height)
            .max(title);
        Size {
            width: (chrome
                .header
                .width
                .max(middle_width)
                .max(chrome.footer.width)
                + pads.inline()
                + lead)
                .min(width),
            // A container with its own text (the window header) is never shorter than that line.
            height: {
                let height = (chrome.header.height
                    + chrome.header_gap
                    + middle_height
                    + chrome.footer.height
                    + pads.block
                    + pads.foot.unwrap_or(pads.block)
                    + pads.top
                    + self.title_band(node, width.saturating_sub(pads.inline())))
                .max(least);
                match self.child(node).max_height {
                    Some(cap) => height.min(cap),
                    None => height,
                }
            },
        }
    }

    pub(in crate::toolkit::layout) fn chrome(
        &self,
        node: &TreeNode,
        sections: &Sections,
        inner_width: u32,
    ) -> Chrome {
        let gap = self.gap(node);
        let header = self.block(
            &sections.header,
            Flow::band(Axis::Vertical, gap),
            inner_width,
        );
        let footer = self.block(
            &sections.footer,
            Flow::band(Axis::Vertical, gap),
            inner_width,
        );
        let sidebar = self.block(
            &sections.sidebar,
            Flow::band(Axis::Horizontal, 0),
            inner_width,
        );
        let has_below = !(sections.content.is_empty() && sections.sidebar.is_empty());
        let header_gap = if sections.header.is_empty() || !has_below {
            0
        } else {
            node.layout
                .header_gap
                .map_or(gap, |name| self.table.metric(name))
        };
        Chrome {
            header,
            sidebar,
            footer,
            header_gap,
        }
    }
}
