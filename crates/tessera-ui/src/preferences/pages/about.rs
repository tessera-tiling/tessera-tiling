// SPDX-License-Identifier: GPL-3.0-or-later
//! The About page of the Preferences window: the identity card (what Tessera is and
//! the environment it runs in as tags), the Session group of the diagnostic snapshot, what the
//! system does not offer, the warnings of the session and the Help group of folds that recover it.
//!
//! Every value here is a fact of the binary or of the running session, so the page changes no
//! preference. A fact the session reported is its own text and travels as the state of the node
//! that states it; the words around it are catalog ids, the reason a fact is missing included.

use tessera_core::conciliation::DivergenceKind;
use tessera_core::model::WorkspaceId;

use super::super::navigation::SectionId;
use super::super::sections::shown_collisions;
use super::super::{
    AboutField, AboutState, DiagnosticRow, DivergenceRow, HiddenControlRow, PreferencesModel,
    area_rules_without_effect, copyright_line, diagnostic_snapshot_state, divergence_message,
    layout_message, rect_code, window_code,
};
use super::about_state::{AboutStatus, StatusMessage};
use super::{cards, integration};
use crate::autostart::AutostartState;
use crate::integration::IntegrationAction;
use crate::preferences::ShortcutRegistration;
use crate::preferences::edit::ControlId;
use crate::toolkit::component::{
    HeadingLevel, Level, Live, Look, NodeKind, NodeState, Role, Symbol, TagTone, TextArg, TextRef,
    TreeNode,
};
use crate::toolkit::fold::{Fold, FoldState};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Align, Axis, Compact, GiveWay, LayoutSpec, SizeRule, Weight};
use crate::toolkit::names::{Measure, Spacing, Text};
use crate::view_model::IntegrationStrip;

mod actions;
mod diagnostics;
mod folds;
mod health;
mod identity;
pub use actions::*;
use diagnostics::*;
pub use folds::*;
use health::*;
use identity::*;

/// The page, a group under `content`: the identity card, the session health strip, the
/// integration group, the Session group of the snapshot, what the system does not offer, the
/// warnings while there are any, and the Help group with its four folds.
///
/// The integration group sits next to the Session card: before it when no window manager is
/// reached, because installing the integration is then the way out of the state the session is
/// in; after it when one is reached. It is nowhere where the session offers no integration.
pub fn page(content: &NodeId, state: &AboutState, model: &PreferencesModel) -> TreeNode {
    build(content, state, model, &mut Commands::default())
}
type Commands = super::state::Bindings<Message>;
pub(super) fn build(
    content: &NodeId,
    state: &AboutState,
    model: &PreferencesModel,
    bindings: &mut Commands,
) -> TreeNode {
    let id = content.keyed("page", SectionId::About.id());
    let (before, after) = if model.debug.window_manager_reachable() {
        (None, integration_group(bindings, &id, &state.integration()))
    } else {
        (integration_group(bindings, &id, &state.integration()), None)
    };
    let mut parts = vec![
        identity(bindings, &id, state),
        health_strip(&id, state, model),
    ];
    parts.extend(before);
    parts.push(diagnostics(bindings, &id, model));
    parts.extend(after);
    parts.push(hidden(&id, state));
    parts.extend(warnings(bindings, &id, model));
    parts.push(help(bindings, &id, state, model));
    // The card of the identity stands a banner gap over what follows it, a little closer than the
    // groups stand to one another.
    parts[1].layout.lead = Some(Spacing::Banner);
    if let Some(version) = &model.general.updates.available {
        use crate::preferences::updates::version_text;
        use tessera_i18n::ids;
        parts[0].layout.lead = Some(Spacing::Banner);
        parts.insert(
            0,
            super::notices::titled(super::notices::banner(
                &id,
                "new-version",
                Level::Success,
                [
                    version_text(ids::UI_NEW_VERSION_AVAILABLE, version),
                    version_text(ids::UI_NEW_VERSION_CARD, env!("CARGO_PKG_VERSION")),
                ],
                None,
            ))
            .with_child(action_button(
                bindings,
                &id,
                Action::NewVersionNotes,
                TextRef::new(ids::UI_BUTTON_NEW_VERSION_NOTES),
            )),
        );
    }
    let page = TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Section),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(parts);
    super::shell::headed(page, SectionId::About, model, None)
}

/// The line that says what a button of the page did, under the page `page`: a note whose level
/// is the outcome, `None` while the state has nothing to say. A message the system gave rides
/// as the node's own text.
pub fn status_node(page: &NodeId, status: &AboutStatus) -> Option<TreeNode> {
    let line = status.line()?;
    let node = TreeNode::new(page.child("status"), NodeKind::Note)
        .with_level(if line.failure {
            Level::Failure
        } else {
            Level::Success
        })
        .with_live(Live::Polite);
    Some(match &line.message {
        StatusMessage::Catalog(message) => node.with_text(TextRef::new(*message)),
        StatusMessage::Reported(reason) => node.with_state(NodeState::Text(reason.clone())),
    })
}

#[derive(Clone, Copy)]
pub(super) enum Message {
    Button(Action),
    Fold(bool),
    Setting,
}
