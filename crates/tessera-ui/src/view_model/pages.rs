// SPDX-License-Identifier: GPL-3.0-or-later
//! The pure state of the preference pages: what each page holds and decides apart from the tree
//! that shows it. The page builders and drivers of `preferences` read it; nothing here reads them.

mod about;
pub(crate) mod areas;
mod diagnostics;
pub(crate) mod layouts;
pub(crate) mod permission;
pub(crate) mod rules;
mod settings;
mod shortcuts;
#[cfg(test)]
mod tests;

pub(crate) use about::IntegrationChange;
pub use about::{
    AboutField, AboutState, LICENSE_URL, copyright_line, license_name, license_text,
    third_party_licenses_file,
};
pub(crate) use diagnostics::DEBUG_INFO_COMMAND;
pub use diagnostics::{DiagnosticsState, HiddenControlsGroup, WarningKind, split_sentence};
pub use layouts::{
    LayoutGalleryEntry, LayoutTable, LayoutTableRow, LayoutsGallery, cycle_moved, cycle_toggled,
    layout_position_changed_text, layout_table, layout_use_in_text, layout_used_in,
    layout_used_in_text, no_main_pane_note,
};
pub(crate) use rules::RuleEditor;
pub use rules::{RulesRequest, RulesSnapshot};
pub use settings::{
    IntegrationFeedback, IntegrationStrip, McpSectionState, SettingsRequest, integration_outcome,
};
pub use shortcuts::{ReservedChord, ShortcutsSnapshot, ShortcutsState};

use crate::toolkit::id::NodeId;

/// What a page answers to the one neutral Escape event. The library sends the event and acts
/// on the answer; it keeps no rule of its own about what Escape drops or when the window closes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Escape {
    /// A draft and the reason under its row were dropped, and nothing reached the session. The
    /// library calls [`Realizer::refresh`](crate::toolkit::realize::Realizer::refresh) on the
    /// node, so the control shows the confirmed value again.
    Refresh(NodeId),
    /// An open editor closed with its draft and nothing was saved. The library realizes the
    /// tree again and gives the focus to the node the page names as the one to return to.
    Closed,
    /// The page holds nothing to drop: the Escape goes on, and the window closes.
    Pass,
}
