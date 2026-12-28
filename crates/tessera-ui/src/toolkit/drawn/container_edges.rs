// SPDX-License-Identifier: GPL-3.0-or-later
//! Edges and gaps painted by native container peers.

use super::{Design, DrawnValues};
use crate::toolkit::component::{GroupFrame, Look, NodeKind};
use crate::toolkit::design_values::DesignValues;
use crate::toolkit::layout::{Axis, ContainerHint, Inset, ShellFrame, TranslationTable};
use crate::toolkit::names::Spacing;

impl DrawnValues {
    pub const TOP_DIVIDER_WIDTH: u32 = 1;

    pub const fn page_bottom_margin(group_spacing: u32, bare_end: bool) -> u32 {
        DesignValues::PAGE_TAIL + if bare_end { 0 } else { group_spacing }
    }

    pub const fn fold_button_inline(&self, hairline: u32) -> u32 {
        self.card.padding_inline.saturating_sub(hairline)
    }

    pub const fn frames_vertical_group(frame: GroupFrame, axis: Axis, in_card: bool) -> bool {
        matches!(frame, GroupFrame::Framed) && matches!(axis, Axis::Vertical) && !in_card
    }

    pub const fn flow_keeps_pad(
        pad: Option<Inset>,
        has_pad: bool,
        banner_body: bool,
        empty_toast: bool,
    ) -> bool {
        has_pad && !matches!(pad, Some(Inset::Start(_))) && !banner_body && !empty_toast
    }

    pub const fn gtk_list_row_divider(
        kind: NodeKind,
        ruled: bool,
        first: bool,
        fold: bool,
    ) -> Option<bool> {
        if matches!(kind, NodeKind::ListRow) && ruled {
            Some(!first || fold)
        } else {
            None
        }
    }

    pub fn gtk_sibling_gap(
        kind: NodeKind,
        first: bool,
        previous: Option<NodeKind>,
        lead: Option<Spacing>,
        hint: ContainerHint,
        (above, _, below): (u32, u32, u32),
        table: &dyn TranslationTable,
    ) -> u32 {
        if kind == NodeKind::Separator && !first {
            above
        } else if previous == Some(NodeKind::Separator) {
            below
        } else if first {
            0
        } else if let Some(lead) = lead {
            table.spacing(lead)
        } else {
            hint.drawn_gap
                .unwrap_or_else(|| hint.gap.map_or(0, |gap| table.spacing(gap)))
        }
    }

    pub const fn gtk_sidebar_separator(regular: u32, xfce_regular: u32) -> (u32, u32, u32) {
        let design = if regular == xfce_regular {
            Design::Xfce
        } else {
            Design::Gnome
        };
        let rule = Self::for_design(design).sidebar_separator;
        (rule.gap_above, rule.thickness, rule.gap_below)
    }

    pub fn gtk_container_pad(
        kind: NodeKind,
        look: Look,
        pad: Option<Inset>,
        table: &dyn TranslationTable,
    ) -> Option<Inset> {
        let (inline, block) = if matches!(kind, NodeKind::Card | NodeKind::Banner) {
            return None;
        } else if kind == NodeKind::Page && matches!(pad, Some(Inset::Space(Spacing::Page))) {
            (
                table.spacing(Spacing::Page),
                table.shell_frame(ShellFrame::PageBlock),
            )
        } else if look == Look::FormRow || (kind == NodeKind::ListRow && pad.is_none()) {
            let inline = match pad {
                Some(Inset::Drawn { inline, .. }) => inline,
                _ => table.spacing(Spacing::RowPadH),
            };
            (inline, table.spacing(Spacing::RowPadV))
        } else {
            return pad;
        };
        Some(Inset::Drawn {
            inline,
            block,
            top: 0,
        })
    }

    pub fn list_row_neighbors<T>(
        rows: &[T],
        at: usize,
        kind: impl Fn(&T) -> Option<NodeKind>,
    ) -> (u32, u32) {
        let is_row = |index| rows.get(index).and_then(&kind) == Some(NodeKind::ListRow);
        let before = u32::from(at.checked_sub(1).is_some_and(is_row));
        let after = u32::from(is_row(at + 1));
        (before, before + 1 + after)
    }
}
