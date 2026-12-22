// SPDX-License-Identifier: GPL-3.0-or-later
//! How the solver reads a node's visibility, axis, alignment, padding, gaps and extent.

use super::*;

impl<T: TranslationTable, M: Fn(&TreeNode, u32) -> Size> Solver<'_, T, M> {
    pub(in crate::toolkit::layout) fn is_visible(&self, node: &TreeNode) -> bool {
        shown(node, self.compact) && (self.table.page_head_in_list() || !node.layout.page_head)
    }

    pub(in crate::toolkit::layout) fn axis(&self, node: &TreeNode) -> Axis {
        if self.is_turned(node) {
            Axis::Vertical
        } else {
            axis_of(&node.layout, self.compact)
        }
    }

    pub(in crate::toolkit::layout) fn align(&self, node: &TreeNode) -> Align {
        if self.is_turned(node) {
            Align::Stretch
        } else {
            align_of(&node.layout, self.compact)
        }
    }

    /// Whether `node` is the row this solver turns vertical.
    pub(in crate::toolkit::layout) fn is_turned(&self, node: &TreeNode) -> bool {
        self.turned.is_some_and(|turned| std::ptr::eq(turned, node))
    }

    /// Whether `node`, `width` wide, turns vertical: the wide form of a titled wrap row under
    /// its [`stack_width`]. The compact form already stacks it.
    pub(in crate::toolkit::layout) fn turns(&self, node: &TreeNode, width: u32) -> bool {
        let stack_under = stack_width(node, self.table);
        !self.compact
            && !self.is_turned(node)
            && stack_under.is_some()
            && row_form(
                axis_of(&node.layout, false),
                &node.layout,
                stack_under,
                width,
            ) == RowForm::Stacked
    }

    /// This solver, with `node` turned vertical: only `node` changes, its children see the
    /// form as before.
    pub(in crate::toolkit::layout) fn turning(&self, node: &TreeNode) -> Solver<'_, T, M> {
        Solver {
            table: self.table,
            drawn: self.drawn,
            measure: self.measure,
            last_line: self.last_line,
            compact: self.compact,
            turned: Some(std::ptr::from_ref(node)),
            insets: self.insets,
            shared: self.shared,
        }
    }

    /// Whether `node`, `width` wide, takes the compact form while the form around it is wide:
    /// a table whose rows have columns that do not fit the widest of their cells
    /// ([`columns_fit`]).
    pub(in crate::toolkit::layout) fn folds(&self, node: &TreeNode, width: u32) -> bool {
        if self.compact || node.kind != NodeKind::Table {
            return false;
        }
        let pads = self.pad(node);
        let inner = width.saturating_sub(pads.start + pads.end);
        let rows: Vec<&TreeNode> = node
            .children
            .iter()
            .filter(|row| self.is_visible(row) && row.layout.columns.is_some())
            .collect();
        let Some(row) = rows.first() else {
            return false;
        };
        let pads = self.pad(row);
        let room = inner.saturating_sub(pads.start + pads.end);
        let widest = rows
            .iter()
            .flat_map(|row| row.children.iter().filter(|part| self.is_visible(part)))
            .map(|part| self.natural(part, room).width)
            .max()
            .unwrap_or(0);
        let parts = row
            .children
            .iter()
            .filter(|part| self.is_visible(part))
            .count();
        row.layout
            .columns
            .is_some_and(|columns| !columns_fit(columns, parts, self.gap(row), room, widest))
    }

    /// This solver in the compact form, for the table that [`Self::folds`].
    pub(in crate::toolkit::layout) fn folding(&self) -> Solver<'_, T, M> {
        Solver {
            table: self.table,
            drawn: self.drawn,
            measure: self.measure,
            last_line: self.last_line,
            compact: true,
            turned: self.turned,
            insets: self.insets,
            shared: self.shared,
        }
    }

    /// The padding inside `node`, at each edge. A card holds what the libraries draw
    /// (`DrawnValues::card`), as its margin does.
    pub(in crate::toolkit::layout) fn pad(&self, node: &TreeNode) -> Pads {
        let pads = self.pad_without_foot(node);
        // A health card leads its text with the glyph of its level and the banner's gap after
        // it (`.health-card .ic`): its text starts past both.
        if node.kind == NodeKind::Card && node.look == Look::StatusBanner && node.symbol.is_some() {
            return Pads {
                start: pads.start
                    + self.table.metric(Measure::IconSide)
                    + self.drawn.banner_icon_gap,
                ..pads
            };
        }
        if node.kind != NodeKind::Page {
            return pads;
        }
        Pads {
            foot: Some(page_foot(node)),
            ..pads
        }
    }

    /// The inset at each side of the page: the page space, or the compact inset when the
    /// window is narrow (`.page` keeps 14 at each side below the wide breakpoint).
    pub(in crate::toolkit::layout) fn page_side(&self) -> u32 {
        if self.compact {
            DesignValues::PAGE_SIDE_COMPACT
        } else {
            self.table.spacing(Spacing::Page)
        }
    }

    pub(in crate::toolkit::layout) fn pad_without_foot(&self, node: &TreeNode) -> Pads {
        let even = |inline, block| Pads {
            start: inline,
            end: inline,
            block,
            top: 0,
            foot: None,
        };
        // A card that names no padding holds its children edge to edge: they pad themselves.
        // A card whose look has a box of its own holds that box's padding.
        if node.kind == NodeKind::Card
            && node.layout.pad.is_some()
            && self.drawn.look_box(node.look).is_none()
        {
            let card = &self.drawn.card;
            return even(card.padding_inline, card.padding_block);
        }
        // A row of a list holds its parts in by the side pad and the row pad, unless a look
        // gives it a box of its own: a boxed row is a card of its own, so it holds what a
        // card holds.
        if node.kind == NodeKind::ListRow
            && pad_of(&node.layout, node.look, self.compact, self.drawn).is_none()
        {
            if node.look == Look::Boxed {
                let card = &self.drawn.card;
                return even(card.padding_inline, card.padding_block);
            }
            let row = DrawnValues::list_row();
            return even(row.padding.inline, row.padding.block);
        }
        let page = node.kind == NodeKind::Page;
        let by = match pad_of(&node.layout, node.look, self.compact, self.drawn) {
            Some(Inset::Space(Spacing::Page)) if page => {
                return Pads {
                    start: self.page_side(),
                    end: self.page_side(),
                    block: self.table.shell_frame(ShellFrame::PageBlock),
                    top: 0,
                    foot: None,
                };
            }
            None => 0,
            Some(Inset::Space(name)) => self.table.spacing(name),
            Some(Inset::Metric(name)) => self.table.metric(name),
            Some(Inset::Drawn { inline, block, top }) => {
                return Pads {
                    start: inline,
                    end: inline,
                    block,
                    top,
                    foot: None,
                };
            }
            Some(Inset::Start(name)) => {
                return Pads {
                    start: self.table.spacing(name),
                    end: 0,
                    block: 0,
                    top: 0,
                    foot: None,
                };
            }
        };
        even(by, by)
    }

    /// The start inset of `child` in a flow along `axis`; only a stack has one.
    pub(in crate::toolkit::layout) fn inset(&self, child: &TreeNode, axis: Axis) -> u32 {
        if axis == Axis::Vertical {
            self.insets.get(&child.id).copied().unwrap_or(0)
        } else {
            0
        }
    }

    pub(in crate::toolkit::layout) fn gap(&self, node: &TreeNode) -> u32 {
        if let Some(Some(gap)) = self.drawn.look_box(node.look).map(|look| look.gap) {
            return gap;
        }
        gap_of(&node.layout, self.compact).map_or(0, |name| self.table.spacing(name))
    }

    /// The space before `child`, when it is not first: its own `lead`, else the flow's `gap`.
    /// A sidebar rule keeps the prototype's gap above the line, not the list gap: the peer
    /// writes the same margin, so the solved frame lands on the native row.
    pub(in crate::toolkit::layout) fn lead(&self, child: &TreeNode, gap: u32) -> u32 {
        if child.kind == NodeKind::Separator {
            return self.drawn.sidebar_separator.gap_above
                + divider_space(child, self.table, self.drawn);
        }
        child.layout.lead_frame.map_or_else(
            || {
                child
                    .layout
                    .lead
                    .map_or(gap, |name| self.table.spacing(name))
            },
            |role| self.table.shell_frame(role),
        ) + divider_space(child, self.table, self.drawn)
    }

    /// The space between the children of a flow: every child after the first brings its lead.
    pub(in crate::toolkit::layout) fn gaps(&self, children: &[&TreeNode], gap: u32) -> u32 {
        children
            .iter()
            .skip(1)
            .map(|child| self.lead(child, gap))
            .sum()
    }

    pub(in crate::toolkit::layout) fn sections<'n>(&self, node: &'n TreeNode) -> Sections<'n> {
        let mut sections = Sections::default();
        let body = body_shown(node);
        for child in node
            .children
            .iter()
            .filter(|child| body && self.is_visible(child))
        {
            match child.layout.region {
                Region::Header => sections.header.push(child),
                Region::Sidebar => sections.sidebar.push(child),
                Region::Content => sections.content.push(child),
                Region::Footer => sections.footer.push(child),
                Region::Overlay => sections.overlay.push(child),
            }
        }
        sections
    }

    /// The extent a rule gives, or none for a node that takes a part of what is left.
    /// `space` is the extent of the container, when it is known.
    pub(in crate::toolkit::layout) fn extent(
        &self,
        rule: SizeRule,
        natural: u32,
        space: Option<u32>,
    ) -> Option<u32> {
        match rule {
            SizeRule::Intrinsic => Some(natural),
            SizeRule::AtLeast(measure) => Some(natural.max(self.table.metric(measure))),
            SizeRule::AtMost(measure) => Some(natural.min(self.table.metric(measure))),
            SizeRule::Control(size) => Some(self.table.control_size(size)),
            SizeRule::Metric(measure) => Some(self.table.metric(measure)),
            SizeRule::Fraction(numerator, denominator) => Some(space.map_or(natural, |space| {
                let part = u64::from(space) * u64::from(numerator) / u64::from(denominator.get());
                u32::try_from(part).unwrap_or(u32::MAX)
            })),
            SizeRule::Fill => None,
        }
    }
}
