// SPDX-License-Identifier: GPL-3.0-or-later
use super::{COMPACT_WIDTH, WIDTH};
use crate::preferences::{
    PreferencesChange, Welcome, WelcomePress, edit::Edit, navigation::SectionId,
};
use crate::toolkit::{
    component::TreeNode, drawn::DrawnValues, id::NodeId, layout::container_form, names::Spacing,
};

/// The destination for a request that may open Welcome instead of Preferences.
#[derive(Debug, PartialEq, Eq)]
pub enum Destination {
    Welcome,
    /// The page asked for. Without one an open window keeps the page that it shows.
    Preferences(Option<SectionId>),
}

pub fn destination(page: Option<SectionId>, pending: bool) -> Destination {
    if page.is_none() && pending {
        Destination::Welcome
    } else {
        Destination::Preferences(page)
    }
}

pub const fn stack_actions(width: u32) -> bool {
    width <= COMPACT_WIDTH
}

/// Work area offered to a Welcome window whose form fits over its footer.
pub fn footer_fitting_room(width: f64, height: f64) -> (f64, f64) {
    (width.min(f64::from(WIDTH)), height - 48.0)
}

/// Spacing between Welcome's scrolling body and its fixed actions.
pub fn footer_gap(footer: &TreeNode) -> Option<Spacing> {
    container_form(&footer.layout, footer.look, false, &DrawnValues::DEFAULT).gap
}

/// Closing the welcome surface leaves the initial arrangement unaccepted.
pub const fn closed() -> PreferencesChange {
    PreferencesChange::PressWelcome(WelcomePress::Closed)
}

pub fn confirms(question: &TreeNode, node: &NodeId, edit: &Edit) -> bool {
    matches!(edit, Edit::Press) && *node == super::super::dialogs::confirm_button_id(&question.id)
}

pub fn tab_order(id: &NodeId) -> u8 {
    match id.name() {
        Some("login" | super::super::dialogs::CANCEL_KEY) => 0,
        Some("later") => 1,
        _ => 2,
    }
}

pub fn default_tab<'a>(eligible: &[&'a NodeId]) -> Option<&'a NodeId> {
    eligible
        .iter()
        .copied()
        .find(|id| id.name() == Some(super::super::dialogs::CANCEL_KEY))
        .or_else(|| eligible.last().copied())
}

pub fn opened(pending: Option<Welcome>) -> Option<PreferencesChange> {
    pending.map(|_| PreferencesChange::WelcomeShown)
}
