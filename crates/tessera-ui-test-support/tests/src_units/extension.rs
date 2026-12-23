// SPDX-License-Identifier: GPL-3.0-or-later
//! A fake extension's section, page, tray entry and icon reach the core surfaces.

use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::WindowSession;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::{
    NavGroup, NavRow, SectionId, SectionRegistryError, anchor_of_key, build_search_index,
    navigation_rows, register_sections,
};
use tessera_ui::preferences::pages::driver::{Follow, PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::{
    ChangeFailure, McpListenerState, PreferencesChange, PreferencesModel, SessionTerms,
};
use tessera_ui::toolkit::component::{Level, Live, NodeKind, NodeState, TextRef};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::tray::{tray_menu, tray_menu_with};
use tessera_ui::tray::{TrayAction, TrayMenuModel};
use tessera_ui_test_support::test_support::extension::{
    CLASHING_SECTIONS, FAKE_ANCHOR, FAKE_DESCRIPTOR, FAKE_FOLDER_ANCHOR, FAKE_ICONS, FAKE_PAGE,
    FAKE_SECTION, FAKE_SECTIONS, FAKE_TRAY_ENTRY, FakePage, FakeSection, FakeTrayEntry,
    TWICE_FAKE_SECTIONS, fake_entry_id, fake_folder_change, fake_folder_id, fake_listener_id,
    fake_page_id, fake_reason_id, fake_submit_id, fake_text_change,
};
use tessera_ui_test_support::{assert_eq, assert_ne};

struct Kinds;

impl Profile for Kinds {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    fn role(kind: NodeKind) -> NodeKind {
        kind
    }
    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn pages(
    sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
) -> PageSet<Kinds> {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let model = PreferencesModel::new(&localizer);
    let session = WindowSession::new(
        localizer,
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
        NoticesState::new(window.clone(), content.clone(), false, false),
    )
    .with_sections(sections);
    PageSet::new(session, window, content)
}

fn has_fake_page(pages: &PageSet<Kinds>) -> bool {
    pages.open(FAKE_SECTION).is_ok_and(|page| {
        page.tree()
            .nodes()
            .any(|node| node.id.to_string().ends_with(FAKE_PAGE))
    })
}

#[test]
fn a_contributed_section_opens_the_extension_page() {
    let pages = pages(vec![std::sync::Arc::new(FakeSection)]);
    let page = pages.open(FAKE_SECTION).expect("the fake page opens");
    assert_eq!(page.section(), FAKE_SECTION);
    assert!(has_fake_page(&pages));
    assert!(pages.open(SectionId::About).is_ok());
}

#[test]
fn without_the_contribution_the_contributed_section_has_no_page() {
    assert!(!has_fake_page(&pages(Vec::new())));
    assert!(pages(Vec::new()).open(SectionId::About).is_ok());
}

#[test]
fn a_registered_section_joins_the_navigation_in_its_group() {
    let core = SectionId::all().len();
    register_sections(&FAKE_SECTIONS).expect("the slug is free");
    let all = SectionId::all();
    assert_eq!(all.len(), core + 1);
    let groups: Vec<NavGroup> = all.iter().map(|section| section.group()).collect();
    let mut sorted = groups.clone();
    sorted.sort();
    assert_eq!(groups, sorted);

    let rows = navigation_rows(all);
    let fake = rows
        .iter()
        .position(|row| *row == NavRow::Item(FAKE_SECTION))
        .expect("the section has a row");
    let group = rows
        .iter()
        .position(|row| *row == NavRow::Caption(FAKE_DESCRIPTOR.group))
        .expect("the contributed group has a caption");
    assert!(group < fake);
    assert!(rows[group..fake].iter().all(|row| match row {
        NavRow::Item(section) => section.group() == FAKE_DESCRIPTOR.group,
        NavRow::Caption(caption) => *caption == FAKE_DESCRIPTOR.group,
        NavRow::Separator => false,
    }));
    assert_eq!(SectionId::from_id(FAKE_DESCRIPTOR.slug), Some(FAKE_SECTION));
}

#[test]
fn a_registered_section_is_searchable() {
    register_sections(&FAKE_SECTIONS).expect("the slug is free");
    assert_eq!(
        anchor_of_key(FAKE_ANCHOR).map(|anchor| anchor.key),
        Some(FAKE_ANCHOR)
    );
    let index = build_search_index(&Localizer::with_locale("en"));
    let entries = index.entries_for(FAKE_SECTION);
    assert_eq!(
        entries
            .iter()
            .map(|entry| entry.anchor.as_str())
            .collect::<Vec<_>>(),
        vec![FAKE_ANCHOR, FAKE_FOLDER_ANCHOR]
    );
}

#[test]
fn a_registered_section_round_trips_through_its_slug() {
    register_sections(&FAKE_SECTIONS).expect("the slug is free");
    let json = serde_json::to_string(&FAKE_SECTION).expect("the section serializes");
    assert_eq!(json, r#"{"Contributed":"fake-extension"}"#);
    let back: SectionId = serde_json::from_str(&json).expect("the slug is registered");
    assert_eq!(back, FAKE_SECTION);
}

#[test]
fn an_unregistered_slug_does_not_deserialize() {
    let json = serde_json::to_string(&FAKE_SECTION).expect("the section serializes");
    assert!(serde_json::from_str::<SectionId>(&json).is_err());
    assert_ne!(SectionId::from_id(FAKE_DESCRIPTOR.slug), Some(FAKE_SECTION));
}

#[test]
fn a_slug_already_taken_is_refused() {
    assert_eq!(
        register_sections(&CLASHING_SECTIONS),
        Err(SectionRegistryError::Collision { slug: "about" })
    );
    assert_eq!(
        register_sections(&TWICE_FAKE_SECTIONS),
        Err(SectionRegistryError::Collision {
            slug: "fake-extension"
        })
    );
}

#[test]
fn sections_register_once() {
    register_sections(&FAKE_SECTIONS).expect("the slug is free");
    assert_eq!(
        register_sections(&FAKE_SECTIONS),
        Err(SectionRegistryError::AlreadyRegistered)
    );
}

#[test]
fn a_contributed_tray_entry_sits_before_the_window_entries() {
    let model = TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid]);
    let core = tray_menu(&model);
    let extended = tray_menu_with(&model, &[Rc::new(FakeTrayEntry)]);
    assert_eq!(extended.nodes().count(), core.nodes().count() + 1);

    let menu = extended.root();
    let keys: Vec<String> = menu
        .children
        .iter()
        .map(|child| child.id.to_string())
        .collect();
    let entry = keys
        .iter()
        .position(|key| key.ends_with(FAKE_TRAY_ENTRY))
        .expect("the entry is in the menu");
    let windows = keys
        .iter()
        .position(|key| key.ends_with("separator-windows"))
        .expect("the separator is in the menu");
    assert_eq!(entry + 1, windows);
    assert_eq!(
        menu.children[entry].action,
        Some(TrayAction::OpenPage(FAKE_SECTION))
    );
}

#[test]
fn an_icon_bundle_answers_its_own_names_only() {
    let icon = FAKE_ICONS
        .icon("fake-extension-symbolic")
        .expect("the bundle ships the icon");
    assert_eq!(icon.sf_symbol, "puzzlepiece");
    assert!(FAKE_ICONS.icon("view-grid-symbolic").is_none());
}

#[test]
fn the_fake_section_shows_the_fake_icon() {
    assert!(FAKE_ICONS.icon(FAKE_DESCRIPTOR.icon_name).is_some());
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn fake_page_with(listener: McpListenerState) -> FakePage {
    let mut model = PreferencesModel::new(&Rc::new(Localizer::with_locale("en")));
    model.general.mcp_listener = listener;
    FakePage::new(content(), Rc::new(move || model.clone()))
}

#[test]
fn the_fake_page_offers_an_entry_two_anchored_buttons_and_follows_the_listener() {
    let page = fake_page_with(McpListenerState::Stopped);
    let id = fake_page_id(&content());
    let tree = page.tree();
    let entry = tree.get(&fake_entry_id(&id)).expect("the entry is shown");
    assert_eq!(entry.kind, NodeKind::TextField);
    assert_eq!(entry.state, NodeState::Text(String::new()));
    let anchors = [fake_submit_id(&id), fake_folder_id(&id)].map(|button| {
        tree.get(&button)
            .and_then(|node| node.anchor.clone())
            .expect("each button is anchored")
    });
    assert_eq!(
        anchors,
        [FAKE_ANCHOR.to_owned(), FAKE_FOLDER_ANCHOR.to_owned()]
    );
    assert!(tree.get(&fake_reason_id(&id)).is_none());
    assert!(tree.get(&fake_listener_id(&id)).is_none());
    assert_eq!(page.follows(), Follow::Listener);
    assert_eq!(page.focus_return(), None);
}

#[test]
fn a_running_listener_is_announced_on_the_fake_page() {
    let page = fake_page_with(McpListenerState::Running);
    let line = page
        .tree()
        .get(&fake_listener_id(&fake_page_id(&content())))
        .expect("the listener line is shown");
    assert_eq!(line.live, Some(Live::Polite));
}

#[test]
fn a_refused_text_keeps_the_text_says_why_and_takes_focus_back() {
    let mut page = fake_page_with(McpListenerState::Stopped);
    let id = fake_page_id(&content());
    assert_eq!(
        page.handle_event(&fake_entry_id(&id), Edit::Text("draft".to_owned())),
        Vec::new()
    );
    let sent = page.handle_event(&fake_submit_id(&id), Edit::Press);
    assert_eq!(sent, vec![PageEffect::Submit(fake_text_change("draft"))]);
    let refused = Err(ChangeFailure::Rejected("refused".to_owned()));
    assert_eq!(
        page.change_answered(&fake_text_change("draft"), &refused),
        vec![PageEffect::Realize]
    );
    let tree = page.tree();
    assert_eq!(
        tree.get(&fake_entry_id(&id)).map(|node| node.state.clone()),
        Some(NodeState::Text("draft".to_owned()))
    );
    let reason = tree
        .get(&fake_reason_id(&id))
        .expect("the refusal is shown");
    assert_eq!(reason.level, Level::Failure);
    assert_eq!(reason.live, Some(Live::Polite));
    assert_eq!(reason.text, Some(TextRef::verbatim("refused")));
    assert_eq!(page.focus_return(), Some(fake_entry_id(&id)));
    page.change_answered(&fake_text_change("draft"), &Ok(()));
    assert!(page.tree().get(&fake_reason_id(&id)).is_none());
}

#[test]
fn the_folder_button_asks_for_a_folder_and_sends_the_choice_for_the_window_to_answer() {
    let mut page = fake_page_with(McpListenerState::Stopped);
    let folder = fake_folder_id(&fake_page_id(&content()));
    assert_eq!(
        page.handle_event(&folder, Edit::Press),
        vec![PageEffect::ChooseFolder {
            action: folder,
            initial: None,
        }]
    );
    let sent = page.folder_chosen("/tmp/chosen".to_owned());
    assert_eq!(
        sent,
        vec![PageEffect::Submit(fake_folder_change("/tmp/chosen"))]
    );
    assert!(matches!(
        fake_folder_change("/tmp/chosen"),
        PreferencesChange::Contributed {
            own_answer: false,
            ..
        }
    ));
}

#[test]
fn only_the_folder_change_raises_the_failed_save_band() {
    let window = NodeId::root(Surface::Preferences).child("window");
    let not_saved = Err(ChangeFailure::NotSaved {
        message: "not saved".to_owned(),
        detail: String::new(),
    });
    let mut notices = NoticesState::new(window, content(), false, false);
    notices.record(
        &fake_text_change("draft"),
        &not_saved,
        SessionTerms::default(),
    );
    assert!(notices.band().is_none());
    notices.record(
        &fake_folder_change("/tmp/chosen"),
        &not_saved,
        SessionTerms::default(),
    );
    let band = notices.band().expect("the window reports the failed save");
    assert!(band.id.to_string().contains("save-failed"));
}

#[test]
fn extension_without_a_grant_is_absent() {
    register_sections(&FAKE_SECTIONS).expect("the slug is free");
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model
        .pages
        .insert(FAKE_SECTION.id().into(), Default::default());
    assert!(!FAKE_SECTION.offered(&model));
    assert!(
        build_search_index(&localizer)
            .offered(&model)
            .entries_for(FAKE_SECTION)
            .is_empty()
    );
    model.features = [tessera_ui::extension::Feature("fake-extension")]
        .into_iter()
        .collect();
    assert!(FAKE_SECTION.offered(&model));
    assert_eq!(
        build_search_index(&localizer)
            .offered(&model)
            .entries_for(FAKE_SECTION)
            .len(),
        2
    );
    model.pages.clear();
    assert!(!FAKE_SECTION.offered(&model));
}
