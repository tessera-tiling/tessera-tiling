// SPDX-License-Identifier: GPL-3.0-or-later
//! The node ids of the Rules page.

use super::*;

/// The Rules page under `content`.
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SectionId::Rules.id())
}

/// The small-window rule under the Rules page.
pub(in crate::preferences::pages) fn small_windows_id(page: &NodeId) -> NodeId {
    page.child("others").child("card").child("small-windows")
}

/// The switch and the threshold field of the small-window rule on the Rules page under
/// `content`.
pub fn small_windows_controls(content: &NodeId) -> (NodeId, NodeId) {
    let line = small_windows_id(&page_id(content));
    (
        line.child(SMALL_WINDOWS_SWITCH),
        line.child(SMALL_WINDOWS_THRESHOLD),
    )
}

pub(super) const SMALL_WINDOWS_SWITCH: &str = "switch";

pub(super) const SMALL_WINDOWS_THRESHOLD: &str = "threshold";

/// The button that adds a rule, on the line of the head of `page`.
pub fn new_id(page: &NodeId) -> NodeId {
    page_head_line(page).child("new")
}

/// The button of the empty list of exceptions that starts the first rule, under `page`.
pub fn empty_action_id(page: &NodeId) -> NodeId {
    list_id(page, RuleSource::Floating { index: 0 })
        .child("empty")
        .child("action")
}

/// The list of `page` that holds the rules of `source`.
pub(super) fn list_id(page: &NodeId, source: RuleSource) -> NodeId {
    page.child(match source {
        RuleSource::Assignment { .. } => "areas",
        RuleSource::Floating { .. } => "exceptions",
    })
    .child("list")
}

/// The control `key` (`enabled`, `edit`, `remove`, `move-earlier`, `move-later`) of the row
/// `row`.
pub fn control_id(row: &NodeId, key: &'static str) -> NodeId {
    row.child("controls").child(key)
}
