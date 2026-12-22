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
    let status = strip.status.as_ref()?;
    let id = group_id(parent);
    let title = TreeNode::new(id.child("title"), NodeKind::Info)
        .with_text(TextRef::new(status.kind.title_id()));
    let description = TreeNode::new(id.child("description"), NodeKind::Note)
        .with_text(TextRef::new(status.kind.description_id()));
    let state = TreeNode::new(id.child("state"), NodeKind::Info).with_text(state_text(status));
    let actions = status.state.actions().iter().map(|&action| {
        TreeNode::new(action_id(parent, action), NodeKind::Button)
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
    let (level, text) = strip.outcome.clone()?;
    Some(note.with_level(level).with_state(NodeState::Text(text)))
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
        lines.push(TextRef::new(tessera_i18n::ids::UI_INTEGRATION_UNAVAILABLE));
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

/// The same pending change and last result back both presentations.
#[derive(Default)]
pub(crate) struct Change {
    pub(crate) running: bool,
    pub(crate) result: Option<crate::IntegrationResult>,
    pub(crate) flow: crate::IntegrationFlow,
}

impl Change {
    pub(crate) fn start(&mut self) {
        self.running = true;
        self.result = None;
    }
    pub(crate) fn finish(&mut self, result: &crate::IntegrationResult) {
        self.flow.finish();
        self.running = false;
        self.result = Some(result.clone());
    }
    pub(super) fn ask(
        &self,
        model: &crate::preferences::PreferencesModel,
        action: IntegrationAction,
    ) -> Vec<super::driver::PageEffect> {
        let Some(handle) = model.debug.integration.as_ref() else {
            return Vec::new();
        };
        let status = handle.status();
        if self.running || !status.state.actions().contains(&action) {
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

pub(super) fn feedback_band(
    page: &mut TreeNode,
    model: &crate::preferences::PreferencesModel,
    running: bool,
    result: Option<&crate::IntegrationResult>,
) {
    use crate::IntegrationOutcome;
    use crate::toolkit::component::Level;
    use tessera_i18n::ids as m;
    if model.debug.integration.is_none() {
        return;
    }
    let id = group_id(&page.id);
    let (level, text, button) = if running {
        (Level::Info, TextRef::new(m::UI_INTEGRATION_WORKING), None)
    } else if let Some(result) = result {
        let (_, message) = crate::view_model::integration_outcome(result, &model.localizer());
        let (level, button) = match result {
            Ok(IntegrationOutcome::Removed { .. }) => return,
            Ok(IntegrationOutcome::Enabled) if !model.debug.window_manager_reachable() => return,
            Ok(IntegrationOutcome::Enabled) => (
                Level::Success,
                Some((id.child("close"), m::UI_BUTTON_CLOSE)),
            ),
            Ok(IntegrationOutcome::NextLogin) => (Level::Info, None),
            _ => (
                Level::Failure,
                Some((
                    action_id(&page.id, IntegrationAction::Install),
                    m::UI_INTEGRATION_RETRY,
                )),
            ),
        };
        (level, TextRef::verbatim(message), button)
    } else {
        return;
    };
    let mut band = super::notices::banner_row(
        id.clone(),
        level,
        [text],
        button.as_ref().map(|(_, label)| TextRef::new(*label)),
    );
    if let Some((node, _)) = button {
        band.children[1].id = node;
    }
    super::notices::band_shape(&mut band, false);
    page.children.retain(|child| child.id != id);
    page.children.insert(0, band);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integration_band_only_offers_a_change_when_unreachable() {
        let page = NodeId::root(crate::toolkit::id::Surface::Preferences);
        let status = IntegrationStatus {
            kind: crate::IntegrationKind::script(),
            state: IntegrationState::Absent,
            location: "/test".to_owned(),
        };
        let band = offer(&page, &status, false).unwrap();
        assert_eq!(
            band.children.last().unwrap().id,
            action_id(&page, IntegrationAction::Install)
        );
        assert!(offer(&page, &status, true).is_none());
    }

    #[test]
    fn integration_band_explains_absent_old_off_and_waiting() {
        use crate::toolkit::layout::Compact;
        let page = NodeId::root(crate::toolkit::id::Surface::Preferences);
        for (state, detail, button) in [
            (
                IntegrationState::Absent,
                "ui-integration-missing-detail",
                "ui-integration-action-install",
            ),
            (
                IntegrationState::Outdated,
                "ui-integration-old-detail",
                "ui-integration-action-update",
            ),
            (
                IntegrationState::Installed,
                "ui-integration-off-detail",
                "ui-integration-action-enable",
            ),
            (IntegrationState::Waiting, "", ""),
        ] {
            let status = IntegrationStatus {
                kind: crate::IntegrationKind::script(),
                state,
                location: String::new(),
            };
            assert!(offer(&page, &status, true).is_none());
            let band = offer(&page, &status, false).unwrap();
            assert_eq!(band.layout.compact, Compact::Stack);
            assert_eq!(
                band.children[0].children[0].text,
                Some(TextRef::new(status.reason()))
            );
            if button.is_empty() {
                assert_eq!(band.children.len(), 1);
            } else {
                assert_eq!(
                    band.children[0].children[1]
                        .text
                        .as_ref()
                        .unwrap()
                        .id
                        .as_str(),
                    detail
                );
                assert_eq!(band.children[1].text.as_ref().unwrap().id.as_str(), button);
            }
        }
    }
}
