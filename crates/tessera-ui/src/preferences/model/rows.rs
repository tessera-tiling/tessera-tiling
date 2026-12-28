// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows of the model that name a workspace, an output or an assignment.

use tessera_core::layout::LayoutId;
use tessera_core::rules::RuleDestination;

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorkspaceLayoutRow {
    pub workspace: u32,
    pub name: String,
    pub layout: LayoutId,
}

/// An output as the layout suggestions see it.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct LayoutSuggestionRow {
    /// The output's storage key: what Apply and Dismiss act on.
    pub output: String,
    /// The output's display name: what the user reads.
    pub name: String,
    pub class: tessera_core::layout::OutputClass,
    /// The width in millimetres: reported by the output when `measured`, else estimated.
    pub width_mm: u32,
    pub measured: bool,
    /// The layout waiting for the user's answer; `None` when nothing is pending.
    pub layout: Option<LayoutId>,
}
/// An exchange suggestion awaiting an explicit decision.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SwapOfferRow {
    pub id: String,
    pub layout: String,
    pub conflict: String,
    #[serde(default)]
    pub outside_cycle: bool,
}
/// A confirmed exchange that can still be undone.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SwapUndoRow {
    pub id: String,
    pub receipt: String,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorkspaceAssignmentRow {
    pub id: String,
    pub window_titles: Vec<String>,
    pub destination: RuleDestination,
    /// Whether the assignment applies to new windows (absent in the file means enabled).
    pub enabled: bool,
}
