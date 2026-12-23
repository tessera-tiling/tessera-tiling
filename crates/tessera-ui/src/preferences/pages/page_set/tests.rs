// SPDX-License-Identifier: GPL-3.0-or-later
//! What each kind of access to Pro leaves on the core pages and the search.

use super::PageSet;
use crate::preferences::navigation::{SectionId, build_search_index};
use crate::preferences::pages::notices::state::NoticesState;
use crate::preferences::{PreferencesModel, WindowSession};
use crate::toolkit::component::Tree;
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::profile::Profile;
use std::rc::Rc;
use tessera_i18n::Localizer;

struct UnitProfile;
impl Profile for UnitProfile {
    fn accent_uptake(_: crate::accent::AccentPart) -> crate::accent::AccentUptake {
        crate::accent::AccentUptake::SystemAccent
    }
    type Role = ();
    fn role(_kind: crate::toolkit::component::NodeKind) -> Self::Role {}
    fn sidebar_role() -> Self::Role {}
}

fn model(gate: bool) -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.features = gate
        .then_some(crate::extension::Feature::CUSTOM_LAYOUTS)
        .into_iter()
        .collect();
    model
}

fn page(model: &PreferencesModel, section: SectionId) -> Tree {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let snapshot = model.clone();
    let session = WindowSession::new(
        localizer,
        Rc::new(|_| Ok(())),
        Rc::new(move || snapshot.clone()),
        NoticesState::new(window.clone(), content.clone(), false, false),
    );
    let pages: PageSet<UnitProfile> = PageSet::new(session, window, content);
    pages
        .open(section)
        .expect("the section has a page")
        .tree()
        .clone()
}

/// Only granted layouts have a card and a search entry.
#[rstest::rstest]
#[case::available(true, true)]
#[case::locked(false, false)]
fn the_custom_layouts_follow_their_gate(#[case] gate: bool, #[case] shown: bool) {
    let model = model(gate);
    let layouts = page(&model, SectionId::Layouts);
    assert_eq!(
        layouts.nodes().any(|node| node.id.name() == Some("custom")),
        shown
    );
    let index = build_search_index(&Localizer::with_locale("en")).offered(&model);
    assert_eq!(
        index
            .entries()
            .iter()
            .any(|entry| entry.anchor.as_str() == "layouts.custom-layouts-folder"),
        shown
    );
}

#[test]
fn both_custom_layout_entries_have_conditional_targets() {
    use crate::preferences::navigation::{Presence, SectionAnchors};
    let SectionAnchors::Controls(controls) = SectionId::Layouts.descriptor().anchors else {
        panic!("Layouts must declare its controls");
    };
    for key in ["layouts.custom", "layouts.custom-layouts-folder"] {
        let entry = controls.iter().find(|entry| entry.key == key).unwrap();
        assert_eq!(entry.presence, Presence::WhenOffered, "{key}");
        assert_eq!(
            entry.requires,
            Some(crate::extension::Feature::CUSTOM_LAYOUTS)
        );
    }
}
