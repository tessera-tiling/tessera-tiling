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
    Some(
        note.with_level(*level)
            .with_state(NodeState::Text(text.clone())),
    )
}

/// The sentence that names the state, with the location the state names.
fn state_text(status: &IntegrationStatus) -> TextRef {
    if status.state == IntegrationState::Waiting {
        return TextRef::new(status.reason());
    }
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
mod feedback_tests {
    use super::*;
    use crate::toolkit::component::Level;
    use crate::toolkit::id::Surface;

    #[test]
    fn feedback_shows_the_outcome_supplied_by_the_page() {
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
        assert!(feedback(&parent, &strip).is_some());
        strip.outcome = Some((Level::Success, String::new()));
        assert!(feedback(&parent, &strip).is_some());
        strip.running = true;
        strip.outcome = None;
        assert!(feedback(&parent, &strip).is_some());
    }
}

/// What an integration in `state` means for the windows.
pub(super) const fn detail(state: &IntegrationState) -> tessera_i18n::Message {
    use tessera_i18n::ids as m;
    match state {
        IntegrationState::Installed => m::UI_INTEGRATION_OFF_DETAIL,
        IntegrationState::Outdated => m::UI_INTEGRATION_OLD_DETAIL,
        _ => m::UI_INTEGRATION_MISSING_DETAIL,
    }
}

pub(super) fn offer(page: &NodeId, status: &IntegrationStatus, reached: bool) -> Option<TreeNode> {
    use crate::toolkit::component::Level;
    if reached {
        return None;
    }
    let title = status.reason();
    let action = IntegrationAction::Install;
    let available = status.state.actions().contains(&action);
    let mut lines = vec![TextRef::new(title)];
    if available {
        lines.push(TextRef::new(detail(&status.state)));
    }
    let mut band = super::notices::banner_row(
        group_id(page),
        if available {
            Level::Warning
        } else {
            Level::Info
        },
        lines,
        available.then(|| TextRef::new(action_label_id(action, &status.state))),
    );
    if available {
        band.children[1].id = action_id(page, action);
        band.children[1].anchor = Some(crate::integration::action_anchor(action).to_owned());
    }
    super::notices::band_shape(&mut band, true);
    Some(band)
}

pub(crate) use crate::view_model::pages::IntegrationChange as Change;

impl Change {
    pub(super) fn ask(
        &self,
        model: &crate::preferences::PreferencesModel,
        action: IntegrationAction,
    ) -> Vec<super::driver::PageEffect> {
        let Some(handle) = model.debug.integration.as_ref() else {
            return Vec::new();
        };
        let status = handle.status();
        if self.running() || !status.state.actions().contains(&action) {
            return Vec::new();
        }
        vec![super::driver::PageEffect::Ask(
            super::dialogs::DialogRequest::Consent {
                action,
                status: status.clone(),
            },
        )]
    }
}

impl Change {
    pub(super) fn start_install(&mut self, model: &crate::preferences::PreferencesModel) {
        self.original = model
            .debug
            .integration
            .as_ref()
            .map(|h| h.status().state.clone());
        self.start();
    }
}

pub(super) fn feedback_band(
    page: &mut TreeNode,
    model: &crate::preferences::PreferencesModel,
    change: &Change,
) {
    use crate::IntegrationOutcome;
    use crate::toolkit::component::Level;
    use tessera_i18n::ids as m;
    let Some(handle) = model.debug.integration.as_ref() else {
        return;
    };
    let id = group_id(&page.id);
    let action = action_id(&page.id, IntegrationAction::Install);
    let (working, failed) = match change.original.as_ref().unwrap_or(&handle.status().state) {
        IntegrationState::Outdated => (m::UI_INTEGRATION_UPDATING, m::UI_INTEGRATION_UPDATE_FAILED),
        IntegrationState::Installed => {
            (m::UI_INTEGRATION_ENABLING, m::UI_INTEGRATION_ENABLE_FAILED)
        }
        _ => (
            m::UI_INTEGRATION_INSTALLING,
            m::UI_INTEGRATION_INSTALL_FAILED,
        ),
    };
    let (level, lines, button) = if change.running() {
        (
            Level::Info,
            vec![TextRef::new(working)],
            Some((action, working)),
        )
    } else if let crate::view_model::IntegrationFeedback::Finished(_, result) = &change.feedback {
        let (_, message) = crate::view_model::integration_outcome(
            handle.status().kind,
            result,
            &model.localizer(),
        );
        let message = TextRef::verbatim(message);
        match result {
            Ok(IntegrationOutcome::Removed { .. }) => return,
            Ok(IntegrationOutcome::Enabled) if !model.debug.window_manager_reachable() => return,
            Ok(IntegrationOutcome::Enabled) => (
                Level::Success,
                vec![message],
                Some((id.child("close"), m::UI_BUTTON_CLOSE)),
            ),
            Ok(IntegrationOutcome::NextLogin) => (Level::Info, vec![message], None),
            // It answers after all, so there is nothing to try again.
            _ if handle.status().state == IntegrationState::Connected => return,
            _ => (
                if result.is_ok() {
                    Level::Warning
                } else {
                    Level::Failure
                },
                vec![TextRef::new(failed), message],
                Some((action, m::UI_INTEGRATION_RETRY)),
            ),
        }
    } else {
        return;
    };
    let mut band = super::notices::banner_row(
        id.clone(),
        level,
        lines,
        button.as_ref().map(|(_, label)| TextRef::new(*label)),
    );
    if let Some((node, _)) = button {
        band.children[1].id = node;
        band.children[1].enabled = !change.running();
    }
    super::notices::band_shape(&mut band, true);
    page.children.retain(|child| child.id != id);
    let index = usize::from(
        page.children
            .first()
            .is_some_and(|node| node.layout.page_head),
    );
    page.children.insert(index, band);
}

#[cfg(test)]
mod tests;
