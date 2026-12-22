// SPDX-License-Identifier: GPL-3.0-or-later
//! The first decision is independent of the Preferences page selection.
use super::{
    ModifierNames, PreferencesModel,
    pages::{previews::layout_preview, shortcuts::keycap_titles_on},
};
use crate::toolkit::component::{Look, NodeKind as Kind, NodeState, TextRef, TreeNode};
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::layout::{Axis, LayoutSpec};
use crate::toolkit::names::Spacing;
use tessera_core::{actions::ids as command, layout::LayoutId};
use tessera_i18n::ids::*;

pub fn key(model: &PreferencesModel, id: &str) -> String {
    let Some(acc) = model
        .shortcuts
        .command_accelerators
        .get(id)
        .filter(|a| !a.is_empty())
    else {
        return String::new();
    };
    let names = model.general.terms.modifier_names;
    keycap_titles_on(names, acc, &model.localizer()).join(if names == ModifierNames::Glyphs {
        ""
    } else {
        "+"
    })
}

pub fn id() -> NodeId {
    NodeId::root(Surface::Secondary).child("welcome")
}

pub fn tree(model: &PreferencesModel) -> Option<TreeNode> {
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
    let keys = root.child("keys");
    let rows = [
        command::CYCLE_LAYOUT,
        command::FOCUS_CW,
        command::SWAP_MAIN,
        command::TOGGLE_FLOAT,
        command::TOGGLE_TILING,
    ]
    .map(|cmd| {
        let label = super::commands::command_label(cmd, &l);
        let chord = key(model, cmd);
        let text = TextRef::verbatim(format!("{label}   {chord}"));
        let mut row = TreeNode::new(keys.child(cmd), Kind::Info).with_text(text.clone());
        row.accessible_name = Some(text);
        row
    });
    let all = key(model, command::SHOW_SHORTCUTS);
    let mut body = TreeNode::new(root.clone(), Kind::SecondarySurface)
        .with_text(TextRef::new(UI_WELCOME_TITLE))
        .with_layout(LayoutSpec {
            pad: Some(Spacing::Page),
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(Kind::SecondarySurface)
        })
        .with_child(local("intro").with_text(TextRef::new(UI_WELCOME_INTRO)))
        .with_child(pictures)
        .with_child(
            TreeNode::new(keys, Kind::Group)
                .with_text(TextRef::new(UI_WELCOME_FIVE))
                .with_children(rows),
        );
    if !all.is_empty() {
        body = body.with_child(local("all").with_text(TextRef::verbatim(format!(
            "{}   {all}",
            l.text(UI_WELCOME_ALL)
        ))));
    }
    if welcome.needs_permission {
        body = body.with_child(local("missing").with_text(TextRef::new(UI_WELCOME_MISSING)));
    }
    let login = TreeNode::new(root.child("login"), Kind::Switch)
        .with_look(Look::CaptionedCheckbox)
        .with_state(NodeState::Checked(welcome.start_at_login.unwrap_or(false)))
        .with_enabled(welcome.start_at_login.is_some())
        .with_text(TextRef::new(UI_WELCOME_LOGIN));
    let footer = root.child("footer");
    let later = TreeNode::new(footer.child("later"), Kind::Button)
        .with_text(TextRef::new(UI_WELCOME_LATER));
    let main = TreeNode::new(footer.child("main"), Kind::Button)
        .with_prominent()
        .with_enabled(welcome.can_arrange || welcome.needs_permission)
        .with_text(TextRef::new(if welcome.needs_permission {
            UI_WELCOME_PERMISSION
        } else {
            UI_WELCOME_ARRANGE
        }));
    Some(
        body.with_child(login)
            .with_child(TreeNode::new(footer, Kind::Footer).with_children([later, main])),
    )
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Change(super::PreferencesChange),
    Permissions,
}

pub fn main_button() -> NodeId {
    id().child("footer").child("main")
}

pub fn event(state: super::Welcome, node: &NodeId, input: super::edit::Edit) -> Option<Action> {
    use super::{PreferencesChange as C, WelcomePress as P, edit::Edit};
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
