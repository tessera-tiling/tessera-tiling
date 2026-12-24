// SPDX-License-Identifier: GPL-3.0-or-later
//! The node ids of the Layouts page.

use super::*;

/// Gallery order follows the layout catalog.
pub(super) fn gallery_order() -> impl Iterator<Item = LayoutId> {
    LAYOUT_ENTRIES.iter().map(|entry| entry.id)
}

/// The layouts the cycle does not hold, in gallery order: what the sheet that adds one offers.
pub(in crate::preferences::pages) fn outside_cycle(state: &CycleState) -> Vec<LayoutId> {
    gallery_order()
        .filter(|id| !state.cycle().contains(id))
        .collect()
}

/// The two columns of the top of the page: the cycle and the card of the layout shown.
pub fn split_id(page: &NodeId) -> NodeId {
    page.child("split")
}

/// The column of the cycle: its heading "Your cycle", followed by the list.
pub fn cycle_id(page: &NodeId) -> NodeId {
    split_id(page).child("cycle")
}

/// The column of the layout shown: the hint on how to reorder the cycle, then the card.
pub fn shown_id(page: &NodeId) -> NodeId {
    split_id(page).child("shown")
}

/// The hint on how to reorder the cycle.
pub fn reorder_hint_id(page: &NodeId) -> NodeId {
    shown_id(page).child("reorder-hint")
}

/// The list that holds a row for each layout of the cycle and the row that adds one.
pub fn gallery_id(page: &NodeId) -> NodeId {
    cycle_id(page).child("gallery")
}

/// The row that opens the choice of a layout to add to the cycle.
pub fn add_id(page: &NodeId) -> NodeId {
    gallery_id(page).child("add")
}

/// The card of the layout shown: its preview, its name, the controls of its main pane and the
/// buttons that move it or take it out.
pub fn detail_id(page: &NodeId) -> NodeId {
    shown_id(page).child("detail")
}

/// The row of the card shown that holds the label and the stepper of the sample windows
/// (`.prev-bar`), under the card.
pub(super) fn sample_row_id(page: &NodeId) -> NodeId {
    detail_id(page).child("prev-bar")
}

/// The stepper that sets how many sample windows the preview draws.
pub(in crate::preferences::pages) fn sample_id(page: &NodeId) -> NodeId {
    sample_row_id(page).child(SAMPLE)
}

/// The title of the card shown, the tag that says where it is in use, its description and the
/// button that puts it in use.
pub(super) fn head_id(page: &NodeId) -> NodeId {
    detail_id(page).child("head")
}

/// The line of the card shown that holds the button that puts its layout in use.
pub(super) fn use_row_id(page: &NodeId) -> NodeId {
    head_id(page).child("use-row")
}

/// The button that puts the layout shown in use.
pub(in crate::preferences::pages) fn use_id(page: &NodeId) -> NodeId {
    use_row_id(page).child(USE)
}

/// The part of the card that holds the controls of the main pane.
pub(super) fn knobs_id(page: &NodeId) -> NodeId {
    detail_id(page).child("main-area")
}

/// The control of the main pane size, in the card of the layout shown.
pub(in crate::preferences::pages) fn main_pane_size_id(page: &NodeId) -> NodeId {
    knobs_id(page).keyed("row", ControlId::MainPaneRatio.id())
}

/// The line of buttons that moves the layout shown and takes it out of the cycle.
pub(super) fn actions_id(page: &NodeId) -> NodeId {
    detail_id(page).child("actions")
}

/// The menu that moves the layout shown to another place in the cycle.
pub fn move_id(page: &NodeId) -> NodeId {
    actions_id(page).child("tools").child("move")
}

/// A move of the Move menu: the place the layout shown takes in the cycle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CycleMove {
    Start,
    Earlier,
    Later,
    End,
}

impl CycleMove {
    pub const ALL: [Self; 4] = [Self::Start, Self::Earlier, Self::Later, Self::End];

    /// The domain key of the menu option.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Earlier => "earlier",
            Self::Later => "later",
            Self::End => "end",
        }
    }

    pub const fn message(self) -> tessera_i18n::Message {
        match self {
            Self::Start => tessera_i18n::ids::UI_LAYOUTS_MOVE_START,
            Self::Earlier => tessera_i18n::ids::UI_LAYOUTS_MOVE_EARLIER,
            Self::Later => tessera_i18n::ids::UI_LAYOUTS_MOVE_LATER,
            Self::End => tessera_i18n::ids::UI_LAYOUTS_MOVE_END,
        }
    }

    /// The place the layout at `from` of a cycle of `length` layouts takes; `None` when the
    /// move leaves it where it is.
    pub fn target(self, from: usize, length: usize) -> Option<usize> {
        let last = length.checked_sub(1)?;
        let to = match self {
            Self::Start => 0,
            Self::Earlier => from.checked_sub(1)?,
            Self::Later => from + 1,
            Self::End => last,
        };
        (from <= last && to <= last && to != from).then_some(to)
    }

    /// The moves the menu offers for the layout at `from`: the ones that change its place.
    pub fn offered(from: usize, length: usize) -> Vec<(Self, usize)> {
        Self::ALL
            .into_iter()
            .filter_map(|step| step.target(from, length).map(|to| (step, to)))
            .collect()
    }
}

/// The button that takes the layout shown out of the cycle.
pub fn remove_id(page: &NodeId) -> NodeId {
    actions_id(page).child("remove")
}
