// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts, Shortcuts and Mouse pages draw their functional header
//! description and carry no slogan.
//!
//! Owner decision (2026-12-03): these three pages show the prototype
//! `header(title, desc)` line — the description that explains the page — and
//! nothing else under the title. No marketing slogan or subtitle line. This is
//! the page-tree half; the catalog half is `tessera-i18n/tests/page_slogan.rs`.

#![forbid(unsafe_code)]

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::sections::{section_header_description_id, section_header_title};
use tessera_ui::toolkit::component::{HeadingLevel, NodeKind, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

struct Few<const FEW: usize>;

impl<const FEW: usize> Profile for Few<FEW> {
    type Role = NodeKind;
    const FEW_OPTIONS: usize = FEW;

    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn localizer() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

/// The tree of the page `section` of a fresh session.
fn tree_of(section: SectionId) -> Tree {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let mut ui = UiModel::for_locale("en");
    ui.preferences = model;
    let snapshot = PreferencesDraft::from_model(ui);
    SettingsState::<Few<{ usize::MAX }>>::new(
        content(),
        section,
        localizer(),
        Box::new(move || snapshot.clone()),
    )
    .expect("the page builds")
    .tree()
    .clone()
}

fn is_slogan_id(id: &str) -> bool {
    ["slogan", "subtitle", "tagline", "strapline"]
        .iter()
        .any(|marker| id.contains(marker))
}

#[test]
fn layouts_shortcuts_and_mouse_draw_their_description_and_no_slogan() {
    let english = Localizer::with_locale("en");

    for section in [SectionId::Layouts, SectionId::Shortcuts, SectionId::Mouse] {
        let tree = tree_of(section);

        // The functional description of the page, matching the prototype header.
        let description_id = section_header_description_id(section);
        let title_text = section_header_title(section, &english);

        let mut head = tree.nodes().filter(|node| node.layout.page_head);
        let head = head
            .next()
            .unwrap_or_else(|| panic!("{section:?} has a page head"));

        let title = head
            .children
            .iter()
            .find(|node| node.kind == NodeKind::Info && node.heading == Some(HeadingLevel::One))
            .unwrap_or_else(|| panic!("{section:?} draws a title"));
        assert_eq!(
            title.text.as_ref().map(|text| text.resolve(&english)),
            Some(title_text),
            "{section:?} draws its functional title"
        );

        let description = head
            .children
            .iter()
            .filter_map(|line| {
                line.children
                    .iter()
                    .find(|node| node.kind == NodeKind::Note)
            })
            .find(|node| {
                node.text
                    .as_ref()
                    .is_some_and(|text| text.id == description_id.as_str())
            })
            .unwrap_or_else(|| {
                panic!(
                    "{section:?} draws its functional description {}",
                    description_id
                )
            });
        assert!(
            !description
                .text
                .as_ref()
                .expect("the description has a text")
                .resolve(&english)
                .trim()
                .is_empty(),
            "{section:?} description is not empty"
        );

        // No slogan or subtitle line anywhere on the page.
        let slogans: Vec<&str> = tree
            .nodes()
            .filter_map(|node| node.text.as_ref())
            .map(|text| text.id.as_str())
            .filter(|id| is_slogan_id(id))
            .collect();
        assert!(
            slogans.is_empty(),
            "{section:?} carries a slogan or subtitle id: {slogans:?}"
        );
    }
}
