// SPDX-License-Identifier: GPL-3.0-or-later
//! The buttons of the About page and the anchors of their actions.

use super::*;

/// What the buttons of the About page ask for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    NewVersionNotes,
    /// Copy the version and the environment.
    Copy,
    /// Read the session's snapshot again.
    Refresh,
    /// Restore the layouts of the configuration.
    ResetLayouts,
    /// Relaunch the controller.
    Relaunch,
    /// Quit Tessera.
    Quit,
    /// Copy the report to share.
    CopyReport,
    /// Open the whole license text.
    ViewLicense,
    /// Open the notices of the third-party code.
    ThirdPartyLicenses,
    /// Go to the Shortcuts page, where the conflicts are fixed.
    OpenShortcuts,
    SaveNow,
    ViewFile,
    Arrange,
    OpenLog,
    /// Install the integration of the session.
    Install,
    /// Remove the integration of the session.
    Remove,
}

impl Action {
    /// The action of the integration group that `self` is, `None` for the buttons of the
    /// page that are not part of it.
    pub const fn integration(self) -> Option<IntegrationAction> {
        match self {
            Self::Install => Some(IntegrationAction::Install),
            Self::Remove => Some(IntegrationAction::Remove),
            _ => None,
        }
    }
}

/// Every action of the page.
pub(super) const ACTIONS: [Action; 16] = [
    Action::NewVersionNotes,
    Action::Copy,
    Action::Refresh,
    Action::ResetLayouts,
    Action::Relaunch,
    Action::Quit,
    Action::CopyReport,
    Action::ViewLicense,
    Action::ThirdPartyLicenses,
    Action::OpenShortcuts,
    Action::SaveNow,
    Action::ViewFile,
    Action::Arrange,
    Action::OpenLog,
    Action::Install,
    Action::Remove,
];

/// The id of the button that asks for `action` on the page `page`. The page builds every
/// button with this id, so a node and the action it asks for cannot drift apart.
pub(super) fn button_id(page: &NodeId, action: Action) -> NodeId {
    match action {
        Action::NewVersionNotes => page.keyed("banner", "new-version").child("action"),
        Action::Copy => cards::card_id(page, "identity")
            .child("actions")
            .child("copy"),
        Action::Refresh => session_id(page).child("actions").child("refresh"),
        Action::ResetLayouts => fold_id(page, "recovery")
            .child("body")
            .child("buttons")
            .child("reset-layouts"),
        Action::Relaunch => fold_id(page, "recovery")
            .child("body")
            .child("buttons")
            .child("relaunch"),
        Action::Quit => fold_id(page, "recovery")
            .child("body")
            .child("buttons")
            .child("quit"),
        Action::CopyReport => fold_id(page, "report")
            .child("body")
            .child("actions")
            .child("copy-report"),
        Action::ViewLicense => fold_id(page, "license")
            .child("body")
            .child("actions")
            .child("view-license"),
        Action::ThirdPartyLicenses => fold_id(page, "license")
            .child("body")
            .child("actions")
            .child("third-party-licenses"),
        // The conflicts line of the warnings holds the way to the Shortcuts page.
        Action::SaveNow => warnings_id(page)
            .child("card")
            .keyed("row", "save-failed")
            .child("retry"),
        Action::ViewFile => warnings_id(page)
            .child("card")
            .keyed("row", "file")
            .child("view"),
        Action::Arrange => warnings_id(page)
            .child("card")
            .keyed("row", "arrangement")
            .child("retry"),
        Action::OpenLog => help_id(page)
            .child("card")
            .keyed("row", "log")
            .child("open"),
        Action::OpenShortcuts => conflicts_row(page).child("open-shortcuts"),
        Action::Install => integration::action_id(page, IntegrationAction::Install),
        Action::Remove => integration::action_id(page, IntegrationAction::Remove),
    }
}

/// What the button `node` of the page `page` asks for, `None` for any other node. A peer
/// that realizes the tree reads the action here, instead of keeping a table of the ids.
pub fn action_of(page: &NodeId, node: &NodeId) -> Option<Action> {
    ACTIONS
        .into_iter()
        .find(|action| button_id(page, *action) == *node)
}

/// The anchor of the button that reads the session's snapshot again.
pub const DEBUG_REFRESH: &str = "debug.refresh";

/// The anchor of the button that restores the layouts of the configuration.
pub const DEBUG_RESET_LAYOUTS: &str = "debug.reset-layouts";

/// The anchor of the button that copies the report to share.
pub const DEBUG_COPY: &str = "debug.copy";

/// The search anchor of the action `action`: the button a search result hands the reader to.
/// `None` for an action the search does not offer (the integration buttons, the shortcuts link,
/// the third-party licenses button).
#[must_use]
pub const fn anchor_of(action: Action) -> Option<&'static str> {
    match action {
        Action::Copy => Some("about.copy"),
        Action::Refresh => Some(DEBUG_REFRESH),
        Action::ResetLayouts => Some(DEBUG_RESET_LAYOUTS),
        Action::Relaunch => Some("debug.recovery-relaunch"),
        Action::Quit => Some("debug.recovery-quit"),
        Action::CopyReport => Some(DEBUG_COPY),
        Action::ViewLicense => Some("about.license-view"),
        Action::NewVersionNotes
        | Action::SaveNow
        | Action::ViewFile
        | Action::Arrange
        | Action::OpenLog
        | Action::OpenShortcuts
        | Action::Install
        | Action::Remove
        | Action::ThirdPartyLicenses => None,
    }
}

/// The button that asks for `action` on the page `page`, carrying the anchor the search
/// names it by.
pub(super) fn action_button(
    bindings: &mut Commands,
    page: &NodeId,
    action: Action,
    text: TextRef,
) -> TreeNode {
    let mut button = action_button_node(bindings, page, action).with_text(text);
    button.read_only = !matches!(
        action,
        Action::ResetLayouts | Action::SaveNow | Action::Arrange
    );
    match anchor_of(action) {
        Some(anchor) => button.with_anchor(anchor),
        None => button,
    }
}

pub(super) fn action_button_node(
    bindings: &mut Commands,
    page: &NodeId,
    action: Action,
) -> TreeNode {
    bindings.control(
        button_id(page, action),
        NodeKind::Button,
        Message::Button(action),
    )
}
