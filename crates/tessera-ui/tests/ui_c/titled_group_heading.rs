// SPDX-License-Identifier: GPL-3.0-or-later
//! Every titled group the core declares carries a heading level, so a library hands the title
//! of the group to its accessibility technology and no library has to pick a level itself.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 3;
    fn role(kind: NodeKind) -> NodeKind {
        kind
    }
    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn untitled_levels(tree: &Tree) -> Vec<String> {
    tree.nodes()
        .filter(|node| {
            node.kind == NodeKind::Group && node.text.is_some() && node.heading.is_none()
        })
        .map(|node| format!("{:?}", node.id))
        .collect()
}

#[test]
fn every_titled_group_of_the_reference_trees_has_a_heading_level() {
    for tree in reference_trees() {
        assert_eq!(untitled_levels(&tree), Vec::<String>::new());
    }
}

#[test]
fn every_titled_group_of_the_settings_pages_has_a_heading_level() {
    for section in SectionId::all().iter().copied() {
        let mut ui = UiModel::for_locale("en");
        ui.preferences = PreferencesModel::new(&Localizer::with_locale("en"));
        let snapshot = PreferencesDraft::from_model(ui);
        let parent = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let state = SettingsState::<Plain>::new(
            parent,
            section,
            Rc::new(Localizer::with_locale("en")),
            Box::new(move || snapshot.clone()),
        )
        .expect("the page builds");
        assert_eq!(
            untitled_levels(state.tree()),
            Vec::<String>::new(),
            "{section:?}"
        );
    }
}
