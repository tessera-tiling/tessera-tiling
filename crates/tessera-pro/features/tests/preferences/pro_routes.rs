// SPDX-License-Identifier: Elastic-2.0
//! What each kind of access to Pro leaves on the core pages, the navigation and the search
//! once Pro contributes its page.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
use tessera_pro::preferences::pro::SECTION;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::{PreferencesModel, WindowSession};
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::PreferencesDraft;

use crate::registered;

struct UnitProfile;
impl Profile for UnitProfile {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = ();
    fn role(_kind: tessera_ui::toolkit::component::NodeKind) -> Self::Role {}
    fn sidebar_role() -> Self::Role {}
}

fn model(access: FeatureAccess) -> PreferencesModel {
    registered();
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    tessera_pro::preferences::set_access(&mut model, &access);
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

fn routes_to_pro(tree: &Tree) -> bool {
    tree.nodes().any(|node| node.opens == Some(SECTION))
}

fn offered_sections(model: &PreferencesModel) -> Vec<SectionId> {
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences = model.clone();
    let localizer = draft.model.localizer();
    draft
        .pages(&localizer)
        .iter()
        .map(|page| page.section)
        .collect()
}

/// On an unknown platform nothing names Pro: no Pro page, no search entry of it, and no route
/// to Pro from the Layouts page.
#[rstest::rstest]
#[case::unknown_platform(FeatureAccess::unknown_platform())]
fn no_unsupported_feature_is_offered(#[case] access: FeatureAccess) {
    let model = model(access);
    let sections = offered_sections(&model);
    assert!(!sections.contains(&SECTION));
    let index = build_search_index(&Localizer::with_locale("en")).offered(&model);
    assert!(index.entries().iter().all(|entry| entry.section != SECTION));
    assert!(!routes_to_pro(&page(&model, SectionId::Layouts)));
}

/// Only Activate remains available in Free.
#[test]
fn free_features_have_no_route_to_the_pro_page() {
    let model = model(FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)));
    let sections = offered_sections(&model);
    assert!(sections.contains(&SECTION));
    assert!(!routes_to_pro(&page(&model, SectionId::Layouts)));
}

#[test]
fn windows_offers_the_licensed_agents_section() {
    use tessera_pro::preferences::{agents, profiles, sync, sync_pane, window_sessions};
    let mut model = model(FeatureAccess::offered(ProStatus::Licensed { holder: None }));
    tessera_ui::extension::set_page_state(
        &mut model,
        sync::SECTION,
        &sync_pane::SyncPaneModel::default(),
    );
    tessera_ui::extension::set_page_state(
        &mut model,
        window_sessions::SECTION,
        &tessera_pro::preferences::window_sessions_pane::WindowSessionsPaneModel::default(),
    );
    model
        .pages
        .insert(profiles::SECTION.id().into(), Default::default());
    let sections = offered_sections(&model);
    for section in [
        agents::SECTION,
        sync::SECTION,
        profiles::SECTION,
        window_sessions::SECTION,
    ] {
        assert!(sections.contains(&section), "{sections:?}");
    }
    tessera_pro::preferences::set_access(
        &mut model,
        &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)),
    );
    assert!(!offered_sections(&model).contains(&agents::SECTION));
}

/// A licence opens everything: no route to Pro is left on the pages it unlocks.
#[test]
fn licensed_features_do_not_route_to_the_pro_page() {
    let model = model(FeatureAccess::offered(ProStatus::Licensed { holder: None }));
    assert!(!routes_to_pro(&page(&model, SectionId::Layouts)));
}

/// The page of the contributed `section`, opened the way the window opens it.
fn contributed(model: &PreferencesModel, section: SectionId) -> Tree {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let snapshot = model.clone();
    tessera_pro::preferences::pages()
        .into_iter()
        .find(|page| page.section() == section)
        .expect("Pro contributes the section")
        .open(content, Rc::new(move || snapshot.clone()))
        .expect("the section has a page")
        .tree()
        .clone()
}

/// The ids of the nodes that stand in a row of a card (`.list > .row`), at any depth under it.
fn carded(tree: &Tree) -> Vec<NodeId> {
    let mut found = Vec::new();
    let mut pending: Vec<&TreeNode> = tree
        .nodes()
        .filter(|node| node.kind == NodeKind::Card)
        .flat_map(|card| &card.children)
        .filter(|row| row.kind == NodeKind::ListRow)
        .collect();
    while let Some(node) = pending.pop() {
        found.push(node.id.clone());
        pending.extend(&node.children);
    }
    found
}

/// The gate of a locked page (`banner('off', …)`): one banner whose last node is the button
/// that opens the Pro page, at the end of the row; no loose link stands beside it.
fn gated(tree: &Tree) -> bool {
    let gate = tree.nodes().any(|node| {
        node.kind == NodeKind::Banner
            && node.children.last().is_some_and(|action| {
                action.kind == NodeKind::Button && action.opens == Some(SECTION)
            })
    });
    let loose = tree
        .nodes()
        .any(|node| node.kind == NodeKind::Link && node.opens == Some(SECTION));
    gate && !loose
}

/// Each licensed page opens without an activation banner and its controls stand
/// in the rows of cards as the prototype groups them (`group(title, rows)`).
#[test]
fn the_pro_pages_follow_the_prototype() {
    use tessera_pro::preferences::{pro, profiles, sync, window_sessions};
    let mut model = model(FeatureAccess::offered(ProStatus::Licensed { holder: None }));
    let sync_pane = tessera_pro::preferences::sync_pane::SyncPaneModel {
        enabled: true,
        folder: Some("walk-sync".into()),
        ..Default::default()
    };
    tessera_ui::extension::set_page_state(&mut model, sync::SECTION, &sync_pane);
    tessera_ui::extension::set_page_state(
        &mut model,
        window_sessions::SECTION,
        &tessera_pro::preferences::window_sessions_pane::WindowSessionsPaneModel::default(),
    );
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    for section in [sync::SECTION, window_sessions::SECTION, profiles::SECTION] {
        assert!(
            !gated(&contributed(&model, section)),
            "{section:?} has a Pro gate"
        );
    }
    let sync = sync::page_id(&content);
    let tree = contributed(&model, sync::SECTION);
    let rows = carded(&tree);
    for id in [sync::choose_id(&sync), sync::now_id(&sync)] {
        assert!(rows.contains(&id), "{id:?} is not in a card row");
    }
    let sessions = window_sessions::page_id(&content);
    let rows = carded(&contributed(&model, window_sessions::SECTION));
    for id in [
        window_sessions::choose_id(&sessions),
        window_sessions::launch_id(&sessions),
    ] {
        assert!(rows.contains(&id), "{id:?} is not in a card row");
    }
    // The name and Save join the card once the reader chooses the windows.
    let choosing = window_sessions::SessionsDraft {
        picks: Some(Vec::new()),
        ..Default::default()
    };
    let page = window_sessions::page(&content, &model, &choosing);
    let rows = carded(&Tree::new(page).expect("the page builds"));
    for id in [
        window_sessions::name_field_id(&sessions),
        window_sessions::save_id(&sessions),
    ] {
        assert!(rows.contains(&id), "{id:?} is not in a card row");
    }
    let profiles = profiles::page_id(&content);
    let rows = carded(&contributed(&model, profiles::SECTION));
    assert!(rows.contains(&profiles::active_id(&profiles)));
    let pro = pro::page_id(&content);
    tessera_pro::preferences::set_access(
        &mut model,
        &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)),
    );
    let tree = contributed(&model, SECTION);
    let rows = carded(&tree);
    assert!(rows.contains(&pro::key_field_id(&pro)));
    let glyphs: Vec<&TreeNode> = tree
        .nodes()
        .filter(|node| node.id.is_under(&pro) && node.kind == NodeKind::Diagram)
        .filter(|node| node.symbol.is_some())
        .collect();
    for glyph in &glyphs {
        if !rows.contains(&glyph.id) {
            continue;
        }
        assert_eq!(glyph.look, tessera_ui::toolkit::component::Look::IconTile);
        assert!(glyph.decorative);
        let row = tree
            .nodes()
            .find(|row| {
                row.children
                    .first()
                    .is_some_and(|first| first.id == glyph.id)
            })
            .expect("tile leads the row");
        assert_eq!(
            row.layout.gap,
            Some(tessera_ui::toolkit::names::Spacing::IconTileGap)
        );
        assert_eq!(
            row.layout.compact,
            tessera_ui::toolkit::layout::Compact::Keep
        );
    }
    assert!(
        glyphs
            .iter()
            .filter(|glyph| rows.contains(&glyph.id))
            .count()
            == 6,
        "the features of Pro are not rows of a card"
    );
}

#[test]
fn broken_configuration_walk_every_contributed_page() {
    use tessera_pro::preferences::{
        sync, sync_pane::SyncChange, window_sessions, window_sessions_pane::WindowSessionChange,
    };
    use tessera_ui::extension::{contributed_of, set_page_state};
    use tessera_ui::preferences::{ConfigurationFault, pages::driver::PageEffect};
    use tessera_ui::view_model::SettingsRequest;
    let mut model = model(FeatureAccess::offered(ProStatus::Licensed { holder: None }));
    set_page_state(&mut model, sync::SECTION, &super::sync::pro_with_conflict());
    set_page_state(
        &mut model,
        window_sessions::SECTION,
        &super::window_sessions::pane(),
    );
    model.configuration_fault = Some(ConfigurationFault {
        title: "Line 2".into(),
        code: Some("2  gap: ]".into()),
        reason: "Invalid".into(),
    });
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let mut disable = 0;
    for section in tessera_pro::preferences::pages() {
        let open = || {
            let snapshot = model.clone();
            section
                .open(content.clone(), Rc::new(move || snapshot.clone()))
                .unwrap()
        };
        let page = open();
        for node in page.tree().nodes().filter(|n| n.enabled) {
            for (input, _) in tessera_app_test_support::control_walk::inputs(node) {
                let effects = open().handle_event(&node.id, input);
                for effect in effects.into_iter().flatten() {
                    match effect {
                        PageEffect::Submit(change) => {
                            if contributed_of::<SyncChange>(&change, sync::SECTION)
                                == Some(SyncChange::Disable)
                            {
                                disable += 1;
                            } else {
                                assert!(
                                    contributed_of::<WindowSessionChange>(
                                        &change,
                                        window_sessions::SECTION
                                    )
                                    .is_some(),
                                    "{} sent {change:?}",
                                    node.id
                                );
                            }
                        }
                        PageEffect::Settings(
                            SettingsRequest::OpenSection(_) | SettingsRequest::Copy(_),
                        ) => {}
                        PageEffect::Settings(_) | PageEffect::ChooseFolder { .. } => {
                            panic!("{} admitted {effect:?}", node.id)
                        }
                        _ => {}
                    }
                }
            }
        }
    }
    assert_eq!(disable, 1);
}

#[test]
fn shortcuts_and_about_do_not_advertise_gated_commands() {
    use tessera_ui::panel::Panel;
    use tessera_ui::preferences::{hidden_controls, sections::describe_command_shortcuts};

    let words = Localizer::with_locale("en");
    for status in [
        ProStatus::Free(FreeReason::Absent),
        ProStatus::Licensed { holder: None },
    ] {
        let mut model = model(FeatureAccess::offered(status));
        let commands = [
            "select-custom-spiral",
            "apply-preset-desk",
            "restore-session-work",
        ];
        for id in commands {
            model
                .shortcuts
                .command_accelerators
                .insert(id.into(), "<Alt>p".into());
        }
        let rows = describe_command_shortcuts(&words, &model);
        assert!(rows.iter().any(|row| row.command == "show-shortcuts"));
        let panel = Panel::build(&model, &words, 1, 1, "tall", [0, 90, 170]);
        for id in commands {
            assert!(!rows.iter().any(|row| row.command == id));
            for band in &panel.bands {
                assert!(
                    band.cards
                        .iter()
                        .chain(band.columns.iter().flatten())
                        .all(|item| item.commands.iter().all(|command| command != id))
                );
            }
        }
        assert!(
            hidden_controls(&model, &words)
                .iter()
                .flat_map(|row| &row.ids)
                .all(|id| !id.starts_with("application.mcp-") && !id.starts_with("layouts.custom"))
        );
        assert!(!routes_to_pro(&page(&model, SectionId::About)));
    }
}
