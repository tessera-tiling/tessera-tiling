// SPDX-License-Identifier: GPL-3.0-or-later
//! The whole preferences window of one section, as the core declares it: the shell with the page
//! of that section under its content node. Each page is built from the core's own page state,
//! the way the window builds it.
#![allow(dead_code)]

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::about;
use tessera_ui::preferences::pages::areas_state::{AreasPageState, AreasSnapshot};
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::preferences::pages::rules::RulesPageState;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::shell::shell;
use tessera_ui::preferences::pages::shortcuts::ShortcutsPageState;
use tessera_ui::preferences::pages::state::Snapshot;
use tessera_ui::preferences::{AboutState, OpenWindows, RulesState};
use tessera_ui::toolkit::component::{Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui::{Design, PreferencesModel};
use tessera_ui_macos::profile::AppKitProfile;

fn window_id() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

/// The node every page hangs from.
fn content() -> NodeId {
    window_id().child("content")
}

/// The page of `section` for `model`, built by the core's page state.
fn page(section: SectionId, model: &PreferencesModel) -> TreeNode {
    let localizer = || Rc::new(Localizer::with_locale("en"));
    let draft = || -> Snapshot {
        let model = model.clone();
        Box::new(move || {
            let mut ui = UiModel::for_locale(model.locale);
            ui.preferences = model.clone();
            PreferencesDraft::from_model(ui)
        })
    };
    let snapshot = || {
        let model = model.clone();
        Box::new(move || model.clone()) as Box<dyn Fn() -> PreferencesModel>
    };
    let tree = match section {
        SectionId::Application | SectionId::Spacing | SectionId::Mouse => {
            SettingsState::<AppKitProfile>::new(content(), section, localizer(), draft())
                .expect("a settings page builds")
                .tree()
                .clone()
        }
        SectionId::Session => {
            let model = model.clone();
            let snapshot =
                Box::new(move || (model.clone(), OpenWindows::Listed(Vec::new()))) as AreasSnapshot;
            AreasPageState::new(content(), snapshot).tree().clone()
        }
        SectionId::Rules => {
            let rules = RulesState::new(
                model.clone(),
                localizer(),
                Rc::new(|| OpenWindows::Listed(Vec::new())),
                None,
            );
            RulesPageState::new(window_id(), rules, snapshot())
                .tree()
                .clone()
        }
        SectionId::Shortcuts => ShortcutsPageState::new(content(), localizer(), snapshot())
            .tree()
            .clone(),
        SectionId::Layouts => {
            LayoutsPageState::<AppKitProfile>::new(content(), localizer(), draft())
                .expect("the layouts page builds")
                .tree()
                .clone()
        }
        SectionId::About => {
            let state = AboutState::new(model.clone(), localizer());
            Tree::new(about::page(&content(), &state, model)).expect("the about page builds")
        }
        SectionId::Contributed(_) => panic!("{section:?} is contributed, not a core page"),
    };
    tree.root().clone()
}

/// The preferences window showing `section`: the shell, with the page of `section` as the last
/// child of its content node.
pub fn window_with_page(section: SectionId) -> Tree {
    let mut model = UiModel::for_locale("en").preferences;
    model.drawn = DrawnValues::for_design(Design::MacOs);
    // A Mac session names the modifier keys by their glyphs, as the application wires it.
    model.general.terms.modifier_names = tessera_ui::preferences::ModifierNames::Glyphs;
    let page = page(section, &model);
    assert!(
        page.id.is_child_of(&content()),
        "{section:?}: the page hangs from the content"
    );
    let shell = shell(|_| true, section, Some(true));
    let mut root = shell.root().clone();
    graft(&mut root, &content(), page);
    Tree::new(root).expect("the page ids are not the shell's")
}

/// Appends `child` to the node `at` under `node`.
fn graft(node: &mut TreeNode, at: &NodeId, child: TreeNode) {
    if node.id == *at {
        node.children.push(child);
        return;
    }
    let inner = node
        .children
        .iter_mut()
        .find(|inner| at.is_under(&inner.id))
        .expect("the shell holds the content node");
    graft(inner, at, child);
}
