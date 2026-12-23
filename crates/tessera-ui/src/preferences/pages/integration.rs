// SPDX-License-Identifier: GPL-3.0-or-later
//! The opt-in integration group of the Preferences window: what the integration of
//! the session is, what state it is in and the changes that state offers. The consent question
//! that precedes any of them is [`dialogs::consent`](super::dialogs::consent).
//!
//! The group is one node tree, declared here so a page that offers it (the AI agents page,
//! and any page the owner sends it to) embeds the same nodes under its own parent
//! ([`group_id`]). What it reports is the state of [`IntegrationStrip`](crate::view_model::IntegrationStrip):
//! the library draws it and sends the neutral event back, it never decides a rule and never
//! reads its widgets. Every text is a catalog id; where the files are is data in the sentence
//! that names it.

use crate::integration::{IntegrationAction, IntegrationState, IntegrationStatus, action_label_id};
use crate::toolkit::component::{Live, NodeKind, NodeState, TextArg, TextRef, TreeNode};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::LayoutSpec;
use crate::toolkit::names::Spacing;
use crate::view_model::IntegrationStrip;

const ACTION_KEY: &str = "action";

/// The id of the integration group under `parent`.
pub fn group_id(parent: &NodeId) -> NodeId {
    parent.child("integration")
}

/// The id of the node that asks for `action`: what a peer reports when the person presses it.
pub fn action_id(parent: &NodeId, action: IntegrationAction) -> NodeId {
    group_id(parent).keyed(ACTION_KEY, name_of(action))
}

/// The action the node `node` of the group under `parent` asks for, `None` for any other
/// node. The inverse of [`action_id`]: a peer that receives a press reads the action here
/// instead of keeping its own table of the buttons of the group.
pub fn action_of(parent: &NodeId, node: &NodeId) -> Option<IntegrationAction> {
    if !node.is_child_of(&group_id(parent)) {
        return None;
    }
    let key = node.key(ACTION_KEY)?;
    [IntegrationAction::Install, IntegrationAction::Remove]
        .into_iter()
        .find(|action| name_of(*action) == key)
}

/// The integration group under `parent`, as `strip` leaves it: what the integration is, what
/// state it is in and the changes that state offers. Pressing one asks the window for the
/// consent question ([`dialogs::consent`](super::dialogs::consent)). Nothing at all where the
/// session offers no integration.
pub fn group(parent: &NodeId, strip: &IntegrationStrip) -> Option<TreeNode> {
    group_with(parent, strip, |action| {
        TreeNode::new(action_id(parent, action), NodeKind::Button)
    })
}
pub(super) fn group_with(
    parent: &NodeId,
    strip: &IntegrationStrip,
    mut button: impl FnMut(IntegrationAction) -> TreeNode,
) -> Option<TreeNode> {
    let status = strip.status.as_ref()?;
    let id = group_id(parent);
    let title = TreeNode::new(id.child("title"), NodeKind::Info)
        .with_text(TextRef::new(status.kind.title_id()));
    let description = TreeNode::new(id.child("description"), NodeKind::Note)
        .with_text(TextRef::new(status.kind.description_id()));
    let state = TreeNode::new(id.child("state"), NodeKind::Info).with_text(state_text(status));
    let actions = status.state.actions().iter().map(|&action| {
        button(action)
            .with_enabled(!strip.running)
            .with_text(TextRef::new(action_label_id(action, &status.state)))
    });
    Some(
        TreeNode::new(id.clone(), NodeKind::Group)
            .with_layout(LayoutSpec {
                gap: Some(Spacing::Related),
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_text(TextRef::new(status.kind.group_title_id()))
            .with_child(title)
            .with_child(description)
            .with_child(state)
            .with_children(actions)
            .with_children(feedback(parent, strip)),
    )
}

/// The id of the note that reports the change: that it runs, or how it ended.
pub fn result_id(parent: &NodeId) -> NodeId {
    group_id(parent).child("result")
}

/// The note under the buttons: "working" while a change runs, how it ended after it, nothing
/// otherwise. A screen reader is told when it changes.
fn feedback(parent: &NodeId, strip: &IntegrationStrip) -> Option<TreeNode> {
    let note = TreeNode::new(result_id(parent), NodeKind::Note).with_live(Live::Polite);
    if strip.running {
        return Some(note.with_text(TextRef::new(tessera_i18n::ids::UI_INTEGRATION_WORKING)));
    }
    let (level, text) = strip.outcome.as_ref()?;
    if *level == crate::toolkit::component::Level::Failure
        && strip.status.as_ref()?.state == IntegrationState::Connected
    {
        return None;
    }
    Some(
        note.with_level(*level)
            .with_state(NodeState::Text(text.clone())),
    )
}

/// The sentence that names the state, with the location the state names.
fn state_text(status: &IntegrationStatus) -> TextRef {
    with_location(TextRef::new(status.state.message_id()), status)
}

/// `text` with the location of `status` filled in, and the system detail where the state has
/// one to report.
fn with_location(text: TextRef, status: &IntegrationStatus) -> TextRef {
    let text = text.arg("path", TextArg::Data(status.location.clone()));
    match &status.state {
        IntegrationState::Unreadable(detail) => text.arg("detail", TextArg::Data(detail.clone())),
        _ => text,
    }
}

/// The key that names `action` among the buttons of the group.
fn name_of(action: IntegrationAction) -> &'static str {
    match action {
        IntegrationAction::Install => "install",
        IntegrationAction::Remove => "remove",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toolkit::component::Level;
    use crate::toolkit::id::Surface;

    #[test]
    fn a_failed_change_leaves_no_retry_once_the_integration_answers() {
        let parent = NodeId::root(Surface::Preferences);
        let mut strip = IntegrationStrip {
            status: Some(IntegrationStatus {
                state: IntegrationState::Installed,
                ..IntegrationStatus::unreachable()
            }),
            running: false,
            outcome: Some((Level::Failure, String::new())),
        };
        assert!(feedback(&parent, &strip).is_some());
        strip.status.as_mut().unwrap().state = IntegrationState::Connected;
        assert!(feedback(&parent, &strip).is_none());
        strip.outcome = Some((Level::Success, String::new()));
        assert!(feedback(&parent, &strip).is_some());
        strip.running = true;
        strip.outcome = None;
        assert!(feedback(&parent, &strip).is_some());
    }
}
