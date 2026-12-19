// SPDX-License-Identifier: GPL-3.0-or-later
//! The title of every preferences page is the core's level-one heading.
//!
//! A reader of a screen reader navigates a page by its headings, and the page names itself by the
//! first one. The core declares it once (the page head title, `HeadingLevel::One`); every provider
//! only reproduces the declaration (the WinUI one is checked live by `winui_headings`). This is the
//! tree half: each page of the session has exactly one level-one heading, it is the page head
//! title, and it names the section.

#![forbid(unsafe_code)]

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::toolkit::component::{HeadingLevel, NodeKind, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

struct Few;

impl Profile for Few {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn tree_of(section: SectionId) -> Tree {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let mut ui = UiModel::for_locale("en");
    ui.preferences = model;
    let snapshot = PreferencesDraft::from_model(ui);
    SettingsState::<Few>::new(
        NodeId::root(Surface::Preferences)
            .child("window")
            .child("content"),
        section,
        Rc::new(Localizer::with_locale("en")),
        Box::new(move || snapshot.clone()),
    )
    .expect("the page builds")
    .tree()
    .clone()
}

#[test]
fn every_page_has_one_level_one_heading_and_it_is_the_page_title() {
    let english = Localizer::with_locale("en");
    for section in SectionId::all().iter().copied() {
        let tree = tree_of(section);
        let level_one: Vec<_> = tree
            .nodes()
            .filter(|node| node.heading == Some(HeadingLevel::One))
            .collect();
        assert_eq!(
            level_one.len(),
            1,
            "{section:?} has exactly one level-one heading: {:?}",
            level_one
                .iter()
                .map(|node| node.id.to_string())
                .collect::<Vec<_>>()
        );
        let title = level_one[0];
        assert_eq!(
            title.kind,
            NodeKind::Info,
            "{section:?}: the level-one heading is the page title line"
        );
        assert_eq!(
            title.text.as_ref().map(|text| text.resolve(&english)),
            Some(section.title(&english)),
            "{section:?}: the level-one heading names the section"
        );
    }
}
