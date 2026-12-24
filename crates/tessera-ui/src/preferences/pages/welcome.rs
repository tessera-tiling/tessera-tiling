// SPDX-License-Identifier: GPL-3.0-or-later
//! The first decision is independent of the Preferences page selection.
use crate::preferences::shortcuts::KEY_JOIN;
use crate::preferences::{
    ModifierNames, PreferencesModel,
    pages::{
        previews::layout_preview,
        rows::{KEY_CAPS, form_row, group_card, key_caps},
        shortcuts::keycap_titles_on,
    },
};
use crate::toolkit::component::{Look, NodeKind as Kind, NodeState, TextRef, Tree, TreeNode};
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::layout::{Axis, LayoutSpec};
use crate::toolkit::names::Spacing;
use tessera_core::{actions::ids as command, layout::LayoutId};
use tessera_i18n::ids::*;

/// The keys of the command `id`, one title per key; empty when it has none.
fn keys(model: &PreferencesModel, id: &str) -> Vec<String> {
    let names = model.general.terms.modifier_names;
    let accelerators = &model.shortcuts.command_accelerators;
    accelerators.get(id).map_or_else(Vec::new, |keys| {
        keycap_titles_on(names, keys, &model.localizer())
    })
}

/// The keys of the command `id` in one word, as a menu writes them.
pub fn key(model: &PreferencesModel, id: &str) -> String {
    let glyphs = model.general.terms.modifier_names == ModifierNames::Glyphs;
    keys(model, id).join(if glyphs { "" } else { KEY_JOIN })
}

pub fn id() -> NodeId {
    NodeId::root(Surface::Secondary).child("welcome")
}

pub fn tree(model: &PreferencesModel) -> Option<TreeNode> {
    Install::default().tree(model)
}

fn build(model: &PreferencesModel) -> Option<TreeNode> {
    let welcome = model.welcome?;
    let root = id();
    let l = model.localizer();
    let local = |key| TreeNode::new(root.child(key), Kind::Note);
    let picture = root.child("picture");
    let pictures = TreeNode::new(picture.clone(), Kind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(Kind::Group)
        })
        .with_children([
            layout_preview(&picture, "before", LayoutId::Floating, &model.drawn),
            layout_preview(&picture, "after", model.selected_layout, &model.drawn),
        ]);
    let group = root.child("keys");
    let spoken = |label: &str, cmd| TextRef::verbatim(format!("{label}   {}", key(model, cmd)));
    let caps = |id: &NodeId, cmd| key_caps(id, keys(model, cmd).into_iter().map(TextRef::verbatim));
    let rows: Vec<_> = [
        command::CYCLE_LAYOUT,
        command::FOCUS_CW,
        command::SWAP_MAIN,
        command::TOGGLE_FLOAT,
        command::TOGGLE_TILING,
    ]
    .into_iter()
    .filter(|cmd| !keys(model, cmd).is_empty())
    .map(|cmd| {
        let label = crate::preferences::commands::command_label(cmd, &l);
        let row = group.child("card").child(cmd);
        let name = TreeNode::new(row.child("copy").child("label"), Kind::Info)
            .with_text(TextRef::verbatim(label.clone()));
        let line = row.child("keys");
        let line = TreeNode::new(line.clone(), Kind::Group)
            .with_layout(KEY_CAPS)
            .with_children(caps(&line, cmd));
        form_row(row, [name], [line]).with_accessible_name(spoken(&label, cmd))
    })
    .collect();
    let heading = if rows.len() == 5 {
        UI_WELCOME_FIVE
    } else {
        UI_SECTION_SHORTCUTS
    };
    let shortcuts =
        (!rows.is_empty()).then(|| group_card(group, Some(TextRef::new(heading)), rows));
    let mut body = TreeNode::new(root.clone(), Kind::SecondarySurface)
        .with_text(TextRef::new(UI_WELCOME_TITLE))
        .with_layout(LayoutSpec {
            pad: Some(Spacing::Page),
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(Kind::SecondarySurface)
        })
        .with_child(local("intro").with_text(TextRef::new(UI_WELCOME_INTRO)))
        .with_child(pictures)
        .with_children(shortcuts);
    if !keys(model, command::SHOW_SHORTCUTS).is_empty() {
        let line = root.child("all");
        let mut caps = caps(&line, command::SHOW_SHORTCUTS);
        caps[0].layout.lead = Some(Spacing::Tight);
        body = body.with_child(
            TreeNode::new(line.clone(), Kind::Group)
                .with_layout(LayoutSpec {
                    line_gap: Some(Spacing::Stacked),
                    wrap: true,
                    ..KEY_CAPS
                })
                .with_accessible_name(spoken(&l.text(UI_WELCOME_ALL), command::SHOW_SHORTCUTS))
                .with_child(
                    TreeNode::new(line.child("label"), Kind::Note)
                        .with_text(TextRef::new(UI_WELCOME_ALL)),
                )
                .with_children(caps),
        );
    }
    if welcome.needs_permission {
        body = body.with_child(local("missing").with_text(TextRef::new(UI_WELCOME_MISSING)));
    }
    let login = TreeNode::new(root.child("login"), Kind::Switch)
        .with_look(Look::CaptionedCheckbox)
        .with_state(NodeState::Checked(welcome.start_at_login.unwrap_or(false)))
        .with_enabled(welcome.start_at_login.is_some())
        .with_disabled_reason(
            welcome
                .start_at_login
                .is_none()
                .then(|| TextRef::new(UI_WELCOME_UNAVAILABLE)),
        )
        .with_text(TextRef::new(UI_WELCOME_LOGIN));
    let footer = root.child("footer");
    // The two answers stand as far apart as the parts of the page.
    let answers = TreeNode::new(footer.clone(), Kind::Footer).with_layout(LayoutSpec {
        gap: body.layout.gap,
        ..LayoutSpec::of(Kind::Footer)
    });
    let later = TreeNode::new(footer.child("later"), Kind::Button)
        .with_text(TextRef::new(UI_WELCOME_LATER));
    let main = TreeNode::new(footer.child("main"), Kind::Button)
        .with_prominent()
        .with_enabled(welcome.can_arrange || welcome.needs_permission)
        .with_disabled_reason(
            (!welcome.can_arrange && !welcome.needs_permission)
                .then(|| TextRef::new(UI_WELCOME_CONNECTING)),
        )
        .with_text(TextRef::new(if welcome.needs_permission {
            UI_WELCOME_PERMISSION
        } else {
            UI_WELCOME_ARRANGE
        }));
    Some(
        body.with_child(login)
            .with_child(answers.with_children([later, main])),
    )
}

/// The page in two parts, for a window that scrolls the content and keeps the answers in place:
/// the content, the answers, and the margin that belongs around both. The content and the answers
/// stand as far apart as the parts of the content.
pub fn split(mut page: TreeNode) -> Option<(TreeNode, TreeNode, Option<Spacing>)> {
    let mut answers = page.children.pop()?;
    let margin = page.layout.pad.take();
    page.kind = Kind::Group;
    answers.kind = Kind::Group;
    Some((page, answers, margin))
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Change(crate::preferences::PreferencesChange),
    Permissions,
}

/// The primary action may be unavailable while reconnecting or awaiting login.
pub fn initial_focus(footer: &TreeNode) -> &NodeId {
    footer
        .children
        .iter()
        .rev()
        .find(|button| button.enabled)
        .map_or(&footer.id, |button| &button.id)
}

pub fn main_button() -> NodeId {
    id().child("footer").child("main")
}

pub fn event(
    state: crate::preferences::Welcome,
    node: &NodeId,
    input: crate::preferences::edit::Edit,
) -> Option<Action> {
    use crate::preferences::{PreferencesChange as C, WelcomePress as P, edit::Edit};
    match input {
        Edit::Toggle(value) if *node == id().child("login") && state.start_at_login.is_some() => {
            Some(Action::Change(C::SetWelcomeStartAtLogin(value)))
        }
        Edit::Press if *node == id().child("footer").child("later") => {
            Some(Action::Change(C::PressWelcome(P::NotNow)))
        }
        Edit::Press if *node == main_button() && state.needs_permission => {
            Some(Action::Permissions)
        }
        Edit::Press if *node == main_button() && state.can_arrange => {
            Some(Action::Change(C::PressWelcome(P::Arrange)))
        }
        _ => None,
    }
}

use crate::{
    IntegrationAction, IntegrationFlow, IntegrationJob, IntegrationOutcome, IntegrationResult,
};

/// Consent belongs to this window, never to the login choice.
#[derive(Default)]
pub struct Install {
    flow: IntegrationFlow,
    job: Option<IntegrationJob>,
    result: Option<IntegrationResult>,
}

impl Install {
    pub fn tree(&self, model: &PreferencesModel) -> Option<TreeNode> {
        let mut root = build(model)?;
        let Some(handle) = model
            .debug
            .integration
            .as_ref()
            .filter(|_| !model.debug.window_manager_reachable())
        else {
            return Some(root);
        };
        let status = handle.status();
        let button = root.children.last_mut()?.children.last_mut()?;
        let mut text = TextRef::new(status.reason());
        let install = IntegrationAction::Install;
        let available = status.state.actions().contains(&install);
        button.enabled = available && self.job.is_none();
        if self.job.is_some() {
            text = TextRef::new(UI_INTEGRATION_WORKING);
        } else if matches!(self.result, Some(Ok(IntegrationOutcome::NextLogin))) {
            button.enabled = false;
            text = TextRef::new(UI_WELCOME_RELOGIN);
        } else if let Some(result) = &self.result {
            let (_, reason) =
                crate::view_model::integration_outcome(status.kind, result, &model.localizer());
            text = TextRef::verbatim(reason);
            if result.is_err() || matches!(result, Ok(IntegrationOutcome::NotEnabled(_))) {
                button.text = Some(TextRef::new(UI_INTEGRATION_RETRY));
            } else {
                button.enabled = false;
            }
        } else if available {
            button.text = Some(TextRef::new(crate::integration::action_label_id(
                install,
                &status.state,
            )));
        }
        button.disabled_reason = (!button.enabled).then(|| text.clone());
        root.children.insert(
            root.children.len() - 2,
            TreeNode::new(id().child("integration"), Kind::Note)
                .with_text(text)
                .with_live(crate::toolkit::component::Live::Polite),
        );
        Some(root)
    }

    pub fn ask(&mut self, model: &PreferencesModel) -> Option<Tree> {
        if model.debug.window_manager_reachable()
            || model.welcome.is_none()
            || matches!(self.result, Some(Ok(IntegrationOutcome::NextLogin)))
        {
            return None;
        }
        let status = model.debug.integration.as_ref()?.status();
        self.flow
            .request(IntegrationAction::Install, &status.state)
            .ok()?;
        let question = Tree::whole(super::dialogs::consent(
            &id(),
            IntegrationAction::Install,
            status,
        ));
        if question.is_none() {
            self.flow.cancel();
        }
        question
    }

    pub fn answer(&mut self, model: &PreferencesModel, yes: bool) -> bool {
        let Some(handle) = model.debug.integration.as_ref().filter(|h| {
            yes && model.welcome.is_some()
                && !model.debug.window_manager_reachable()
                && h.status()
                    .state
                    .actions()
                    .contains(&IntegrationAction::Install)
        }) else {
            self.flow.cancel();
            return false;
        };
        let Some(consent) = self.flow.confirm() else {
            return false;
        };
        self.result = None;
        self.job = Some(handle.spawn(consent));
        true
    }

    pub fn poll(&mut self) -> bool {
        let Some(result) = self.job.as_ref().and_then(IntegrationJob::poll) else {
            return false;
        };
        self.result = Some(result);
        self.flow.finish();
        self.job = None;
        true
    }
}
