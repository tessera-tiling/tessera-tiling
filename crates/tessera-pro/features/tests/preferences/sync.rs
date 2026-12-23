// SPDX-License-Identifier: Elastic-2.0
//! The Sync page: absent where sync is not offered, a Pro notice where it is locked, and the
//! folder, status and conflicts where it is available. Its inputs ask for sync changes.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_pro::preferences::sync::{self, SECTION};
use tessera_pro::preferences::sync_pane::{SyncAccess, SyncChange, SyncPaneModel};
use tessera_pro::preferences::sync_state::{SyncEffect, SyncPageState};
use tessera_ui::extension::{contributed_change, set_page_state};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::preferences::{PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{Level, Look, NodeKind, TextArg, TextRef, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Compact;

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn model(sync: SyncPaneModel) -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    set_page_state(&mut model, SECTION, &sync);
    model
}

pub(super) fn pro_with_conflict() -> SyncPaneModel {
    SyncPaneModel {
        access: SyncAccess::Available,
        enabled: true,
        folder: Some("/home/ana/Sync/tessera".into()),
        machine: Some("laptop".into()),
        last_export_minutes: Some(2),
        last_import_minutes: None,
        machines: vec![tessera_app::SyncComputer {
            machine: "abcd123456".into(),
            label: "desktop".into(),
            system: Some("Linux".into()),
            format: 2,
            ..Default::default()
        }],
        unreachable: false,
        waiting: Vec::new(),
        conflicts: vec![tessera_app::SyncConflict {
            key: "gaps.inner".into(),
            label: "desktop".into(),
            local: Some(8.into()),
            remote: Some(12.into()),
        }],
        restored: Vec::new(),
        last_error: None,
    }
}

/// The change the page sends for `change`.
fn change(change: SyncChange) -> PreferencesChange {
    contributed_change(SECTION, &change, false)
}

fn state(sync: SyncPaneModel) -> SyncPageState {
    let model = model(sync);
    SyncPageState::new(content(), Rc::new(move || model.clone()))
}

#[test]
fn the_section_follows_pro_in_the_pro_group() {
    crate::registered();
    assert_eq!(SECTION.id(), "sync");
    assert_eq!(SECTION.group(), tessera_pro::preferences::GROUP);
    let all = SectionId::all();
    let pro = all
        .iter()
        .position(|s| *s == tessera_pro::preferences::pro::SECTION)
        .unwrap();
    assert_eq!(all[pro + 1], SECTION);
}

#[test]
fn the_section_is_offered_unless_sync_is_unsupported() {
    crate::registered();
    for (access, offered) in [
        (SyncAccess::Available, true),
        (SyncAccess::Locked, true),
        (SyncAccess::Unsupported, false),
    ] {
        let model = model(SyncPaneModel {
            access,
            ..SyncPaneModel::default()
        });
        assert_eq!(SECTION.offered(&model), offered, "{access:?}");
        let index = build_search_index(&Localizer::with_locale("en")).offered(&model);
        let listed = index.entries().iter().any(|entry| entry.section == SECTION);
        assert_eq!(listed, offered, "{access:?}");
    }
}

#[test]
fn locked_sync_carries_no_navigation_marker() {
    tessera_pro::i18n::register();
    crate::registered();
    use tessera_ui::preferences::pages::{nav, shell};
    let localizer = Localizer::with_locale("en");
    let row_id = nav::item_id(SECTION);
    for access in [
        SyncAccess::Locked,
        SyncAccess::Available,
        SyncAccess::Unsupported,
    ] {
        let model = model(SyncPaneModel {
            access,
            ..SyncPaneModel::default()
        });
        let shell = shell::shell_with(
            |section| section.offered(&model),
            SectionId::Application,
            None,
            &shell::ShellOptions {
                badges: shell::section_badges(&model),
                ..shell::ShellOptions::default()
            },
        );
        let row = shell.get(&row_id);
        let selector = shell.get(&nav::selector_id()).unwrap();
        let option = selector
            .options
            .iter()
            .find(|option| option.key == SECTION.id());
        if access == SyncAccess::Unsupported {
            assert!(row.is_none());
            assert!(option.is_none());
            continue;
        }
        let row = row.unwrap();
        assert!(row.enabled, "a locked page still explains the gate");
        assert!(row.children.is_empty(), "{access:?}");
        assert_eq!(row.accessible_name, None, "{access:?}");
        let name = row.text.as_ref().unwrap().resolve(&localizer);
        assert_eq!(name, "Sync");
        assert_eq!(option.unwrap().text.resolve(&localizer), name);
    }
}

#[test]
fn a_locked_page_says_it_needs_pro_and_keeps_only_turning_off() {
    let mut page = state(SyncPaneModel {
        access: SyncAccess::Locked,
        ..pro_with_conflict()
    });
    let id = page.page_id();
    let tree = page.tree();
    assert!(tree.get(&id.child("locked")).is_some());
    assert!(tree.get(&id.child("privacy")).is_some());
    for anchor in ["sync.folder", "sync.now"] {
        let node = tree.node_of_anchor(anchor).expect(anchor);
        assert!(!node.enabled, "{anchor} is inert");
        assert!(node.disabled_reason.is_some(), "{anchor} says why");
    }
    assert!(tree.get(&sync::disable_id(&id)).expect("disable").enabled);
    for node in [
        sync::choose_id(&id),
        sync::now_id(&id),
        sync::take_id(&id, "gaps.inner", true),
    ] {
        assert_eq!(
            page.handle_event(&node, Edit::Press)
                .expect("a bound control"),
            Vec::new()
        );
    }
    assert_eq!(
        page.handle_event(&sync::disable_id(&id), Edit::Press)
            .expect("a bound control"),
        vec![SyncEffect::Change(change(SyncChange::Disable))]
    );
}

#[test]
fn a_locked_page_leads_to_the_pro_page() {
    let mut page = state(SyncPaneModel {
        access: SyncAccess::Locked,
        ..pro_with_conflict()
    });
    let link = page.page_id().child("locked").child("action");
    let button = page.tree().get(&link).expect("the Pro button");
    assert_eq!(button.kind, NodeKind::Button);
    assert_eq!(button.opens, Some(tessera_pro::preferences::pro::SECTION));
    tessera_pro::i18n::register();
    assert_eq!(
        button
            .text
            .as_ref()
            .expect("button label")
            .resolve(&Localizer::with_locale("en")),
        "Tessera Pro"
    );
    assert_eq!(
        page.handle_event(&link, Edit::Press)
            .expect("a bound control"),
        vec![SyncEffect::Navigate(tessera_pro::preferences::pro::SECTION)]
    );
    let available = state(pro_with_conflict());
    assert!(available.tree().get(&link).is_none());
}

#[test]
fn the_configured_folder_is_read_only() {
    let page = state(pro_with_conflict());
    let folder = page
        .tree()
        .get(&sync::folder_path_id(&page.page_id()))
        .expect("configured folder is visible");
    assert_eq!(folder.kind, NodeKind::Info);
    assert_eq!(
        folder
            .text
            .as_ref()
            .unwrap()
            .resolve(&Localizer::with_locale("en")),
        "/home/ana/Sync/tessera"
    );
}

#[test]
fn the_folder_row_stacks_its_button_under_the_path() {
    use tessera_ui::toolkit::layout::Axis;
    let page = state(pro_with_conflict());
    let id = page.page_id();
    let row = id.child("folder").child("card").keyed("row", "path");
    let line = page
        .tree()
        .get(&row)
        .expect("the folder row is on the page");
    let order: Vec<_> = line.children.iter().map(|child| child.id.clone()).collect();
    assert_eq!(order, [row.child("copy"), row.child("controls")]);
    assert_eq!(line.layout.axis, Axis::Vertical);
    let controls = page
        .tree()
        .get(&row.child("controls"))
        .expect("the buttons are under the path");
    assert_eq!(controls.children[0].children[0].id, sync::choose_id(&id));
}

/// The buttons share a line, and stand one under the other only in the narrow window.
#[test]
fn the_buttons_of_the_folder_share_a_line_in_the_wide_window() {
    use tessera_ui::toolkit::layout::Axis;
    let page = state(pro_with_conflict());
    let id = page.page_id();
    let tree = page.tree();
    let line = tree
        .nodes()
        .find(|node| {
            let buttons: Vec<_> = node.children.iter().map(|child| child.id.clone()).collect();
            buttons == [sync::choose_id(&id), sync::disable_id(&id)]
        })
        .expect("one node holds the two buttons");
    assert_eq!(line.layout.axis, Axis::Horizontal);
    assert_eq!(line.layout.compact, Compact::Stack);
    // A line held by the row itself flows instead of stacking on GTK.
    let row = id.child("folder").child("card").keyed("row", "path");
    let row = tree.get(&row).expect("the folder row is on the page");
    assert!(row.children.iter().all(|child| child.id != line.id));
}

/// The two buttons of a row are wider than the narrow window in several languages.
#[test]
fn the_buttons_of_a_conflict_go_under_its_key_in_the_narrow_window() {
    let page = state(pro_with_conflict());
    let card = page.page_id().child("conflicts").child("card");
    let row = card.keyed("conflict", "gaps.inner");
    assert_eq!(
        page.tree()
            .get(&row)
            .expect("the conflict row")
            .layout
            .compact,
        Compact::Stack
    );
}

#[test]
fn an_available_page_answers_its_anchors_and_shows_the_conflict_band() {
    let page = state(pro_with_conflict());
    let tree = page.tree();
    for anchor in ["sync.folder", "sync.now", "sync.conflicts"] {
        assert!(tree.node_of_anchor(anchor).is_some(), "{anchor}");
    }
    let band = tree
        .get(&page.page_id().child("conflict-notice"))
        .expect("the conflict band");
    assert_eq!(band.level, Level::Warning);
    assert!(tree.get(&page.page_id().child("locked")).is_none());
}

#[test]
fn no_conflict_means_no_band() {
    crate::registered();
    let page = state(SyncPaneModel {
        conflicts: Vec::new(),
        ..pro_with_conflict()
    });
    assert!(
        page.tree()
            .get(&page.page_id().child("conflict-notice"))
            .is_none()
    );
    assert!(page.tree().node_of_anchor("sync.conflicts").is_none());
    let index = build_search_index(&Localizer::with_locale("en")).offered(&model(SyncPaneModel {
        conflicts: Vec::new(),
        ..pro_with_conflict()
    }));
    assert!(
        index
            .entries()
            .iter()
            .all(|entry| entry.anchor != "sync.conflicts")
    );
}

#[test]
fn the_buttons_ask_for_their_sync_changes() {
    let mut page = state(pro_with_conflict());
    let id = page.page_id();
    assert_eq!(
        page.handle_event(&sync::choose_id(&id), Edit::Press)
            .expect("a bound control"),
        vec![SyncEffect::ChooseFolder {
            action: sync::choose_id(&id),
            initial: Some("/home/ana/Sync/tessera".into()),
        }]
    );
    let cases = [
        (sync::disable_id(&id), change(SyncChange::Disable)),
        (sync::now_id(&id), change(SyncChange::Now)),
        (
            sync::take_id(&id, "gaps.inner", false),
            change(SyncChange::Resolve {
                key: "gaps.inner".into(),
                take_remote: false,
            }),
        ),
        (
            sync::take_id(&id, "gaps.inner", true),
            change(SyncChange::Resolve {
                key: "gaps.inner".into(),
                take_remote: true,
            }),
        ),
    ];
    for (node, change) in cases {
        assert_eq!(
            page.handle_event(&node, Edit::Press)
                .expect("a bound control"),
            vec![SyncEffect::Change(change)]
        );
    }
}

#[test]
fn a_first_choice_does_not_need_an_initial_path() {
    let mut page = state(SyncPaneModel {
        folder: None,
        ..pro_with_conflict()
    });
    let id = page.page_id();
    assert_eq!(
        page.handle_event(&sync::choose_id(&id), Edit::Press)
            .expect("a bound control"),
        vec![SyncEffect::ChooseFolder {
            action: sync::choose_id(&id),
            initial: None
        }]
    );
}

fn holds(node: &TreeNode, id: &NodeId) -> bool {
    node.children
        .iter()
        .any(|child| child.id == *id || holds(child, id))
}

#[test]
fn this_machine_is_the_title_of_the_row_that_syncs_now() {
    let page = state(pro_with_conflict());
    let tree = page.tree();
    let now = sync::now_id(&page.page_id());
    let row = tree
        .nodes()
        .filter(|n| n.kind == NodeKind::ListRow && holds(n, &now))
        .last()
        .expect("Sync now sits in a row");
    let machine = TextRef::new(tessera_pro::i18n::ids::UI_SYNC_MACHINE_LABEL)
        .arg("label", TextArg::Data("laptop".into()));
    assert!(
        row.children
            .iter()
            .flat_map(|child| std::iter::once(child).chain(&child.children))
            .any(|n| n.kind == NodeKind::Info && n.text.as_ref() == Some(&machine)),
        "the line of this machine titles the row whose button is Sync now"
    );
}

#[test]
fn the_last_export_and_import_share_one_line_of_the_status_row() {
    let page = state(SyncPaneModel {
        last_export_minutes: Some(3),
        last_import_minutes: Some(5),
        ..pro_with_conflict()
    });
    let tree = page.tree();
    let now = sync::now_id(&page.page_id());
    let row = tree
        .nodes()
        .filter(|n| n.kind == NodeKind::ListRow && holds(n, &now))
        .last()
        .expect("Sync now sits in a row");
    tessera_pro::i18n::register();
    let localizer = Localizer::with_locale("en");
    let lines: Vec<String> = row
        .children
        .iter()
        .filter(|child| !holds(child, &now) && child.id != now)
        .flat_map(|child| &child.children)
        .filter_map(|n| n.text.as_ref().map(|text| text.resolve(&localizer)))
        .collect();
    assert_eq!(
        lines,
        [
            "This machine: laptop",
            "Changed on both computers",
            "Last export: 3 min ago · Last import: 5 min ago",
        ],
        "the status row reads as the prototype's: one line for both exchanges"
    );
}

#[test]
fn shared_and_local_lists_are_visible_even_when_locked() {
    tessera_pro::i18n::register();
    crate::registered();
    for access in [SyncAccess::Locked, SyncAccess::Available] {
        let page = state(SyncPaneModel {
            access,
            ..pro_with_conflict()
        });
        let l = Localizer::with_locale("en");
        let text = page
            .tree()
            .nodes()
            .filter_map(|n| n.text.as_ref().map(|t| t.resolve(&l)))
            .collect::<Vec<_>>()
            .join("\n");
        for title in [
            "Goes to every computer",
            "Stays on this computer",
            "Window sessions and context profiles",
            "Distance from screen edges",
            "Preferences style",
            "Arrange windows",
        ] {
            assert!(text.contains(title), "{text}");
        }
        if access == SyncAccess::Locked {
            assert!(
                !page
                    .tree()
                    .get(&sync::choose_id(&page.page_id()))
                    .unwrap()
                    .enabled
            );
            assert!(!text.contains("desktop"));
        } else {
            for item in ["desktop · Linux", "Here: 8", "desktop: 12"] {
                assert!(text.contains(item), "{text}");
            }
        }
    }
}

#[test]
fn the_page_distinguishes_missing_folders_and_both_update_directions() {
    tessera_pro::i18n::register();
    let l = Localizer::with_locale("en");
    for (format, missing, expected) in [
        (1, false, "Update Tessera on that computer"),
        (3, false, "Update Tessera on this computer"),
        (2, true, "Tessera cannot find the folder"),
    ] {
        let mut data = pro_with_conflict();
        data.unreachable = missing;
        data.machines[0].label.clear();
        data.machines[0].format = format;
        data.machines[0].written_at_unix = 86400;
        let page = state(data);
        let text = page
            .tree()
            .nodes()
            .filter_map(|n| n.text.as_ref().map(|t| t.resolve(&l)))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains(expected), "{text}");
        assert!(text.contains("abcd1234"));
        assert_eq!(text.contains("Delete the folder"), format == 1);
        assert_eq!(text.contains("1970-01-02"), format == 1);
    }
}

/// The name of a script and its text come from the folder: the page shows neither a line that the
/// name forges nor a mark that turns it around, and the answer still names the real one.
#[test]
fn the_page_shows_no_control_character_of_a_script() {
    tessera_pro::i18n::register();
    let key = "layouts/a\u{1b}]0;title\u{202e}\n.js";
    let mut sync = pro_with_conflict();
    sync.conflicts[0].key = key.into();
    sync.conflicts[0].remote = Some("one\n\u{202e}two".into());
    sync.last_error = Some(format!("unread: {key}"));
    let mut page = state(sync);
    let tree = page.tree().clone();
    let localizer = Localizer::with_locale("en");
    let mut texts = Vec::new();
    let mut open = vec![tree.root()];
    while let Some(node) = open.pop() {
        texts.extend(node.text.as_ref().map(|text| text.resolve(&localizer)));
        open.extend(&node.children);
    }
    let all = texts.join("|");
    assert!(all.contains("layouts/a]0;title.js"), "{all:?}");
    assert!(all.contains("unread: layouts/a]0;title.js"), "{all:?}");
    assert!(all.contains("one\ntwo"), "{all:?}");
    let id = sync::page_id(&content());
    assert_eq!(
        page.handle_event(&sync::take_id(&id, key, true), Edit::Press)
            .expect("a bound control"),
        vec![SyncEffect::Change(change(SyncChange::Resolve {
            key: key.into(),
            take_remote: true,
        }))]
    );
}

#[test]
fn the_notice_of_what_came_back_names_it_until_it_is_closed() {
    tessera_pro::i18n::register();
    let id = sync::page_id(&content());
    let close = sync::close_restored_id(&id);
    let with = |access, restored: &[&str]| {
        state(SyncPaneModel {
            access,
            restored: restored.iter().map(|path| (*path).to_owned()).collect(),
            ..pro_with_conflict()
        })
    };
    let mut page = with(
        SyncAccess::Available,
        &["/home/ana/a.yml", "/home/ana/layouts"],
    );
    let notice = page.tree().get(&id.keyed("banner", "restored")).unwrap();
    assert_eq!(notice.level, Level::Warning);
    let spoken = notice.accessible_name.as_ref().unwrap();
    let spoken = spoken.resolve(&Localizer::with_locale("en"));
    assert!(spoken.contains("were missing"), "{spoken}");
    assert!(
        spoken.contains("a.yml") && spoken.contains("layouts"),
        "{spoken}"
    );
    assert_eq!(
        page.handle_event(&close, Edit::Press)
            .expect("a bound control"),
        vec![SyncEffect::Change(change(SyncChange::CloseRestored))]
    );
    for (access, restored) in [
        (SyncAccess::Available, [].as_slice()),
        (SyncAccess::Locked, ["/home/ana/a.yml"].as_slice()),
    ] {
        assert!(with(access, restored).tree().get(&close).is_none());
    }
}

/// The folder is a form; this machine and the conflicts are lists of rows on a card.
#[test]
fn the_status_and_the_conflicts_are_lists_and_the_folder_is_a_form() {
    crate::registered();
    let page = sync::page(&content(), &model(pro_with_conflict()));
    let look = |group: &'static str| {
        let card = sync::page_id(&content()).child(group).child("card");
        let node = page.children.iter().flat_map(|part| &part.children);
        node.clone()
            .find(|node| node.id == card)
            .expect("the card")
            .look
    };
    assert_eq!(look("status"), Look::RowList);
    assert_eq!(look("conflicts"), Look::RowList);
    assert_eq!(look("folder"), Look::Plain);
}

#[test]
fn broken_configuration_walk_allows_only_disable_in_sync() {
    use tessera_ui::extension::contributed_of;
    let mut model = model(pro_with_conflict());
    model.configuration_fault = Some(tessera_ui::preferences::ConfigurationFault {
        title: "Broken".into(),
        code: None,
        reason: "Invalid".into(),
    });
    let mut page = SyncPageState::new(content(), Rc::new(move || model.clone()));
    let id = page.page_id();
    for blocked in [
        sync::choose_id(&id),
        sync::now_id(&id),
        sync::take_id(&id, "gaps.inner", true),
        sync::take_id(&id, "gaps.inner", false),
    ] {
        let node = page.tree().get(&blocked).unwrap();
        assert!(!node.enabled && node.disabled_reason.is_some(), "{blocked}");
        assert_eq!(page.handle_event(&blocked, Edit::Press), Some(Vec::new()));
    }
    let enabled: Vec<_> = page
        .tree()
        .nodes()
        .filter(|node| node.enabled && node.kind == NodeKind::Button)
        .map(|node| node.id.clone())
        .collect();
    let mut disabled = false;
    for node in enabled {
        for effect in page.handle_event(&node, Edit::Press).into_iter().flatten() {
            match effect {
                SyncEffect::Change(change) => {
                    assert_eq!(
                        contributed_of::<SyncChange>(&change, SECTION),
                        Some(SyncChange::Disable)
                    );
                    disabled = true;
                }
                SyncEffect::ChooseFolder { .. } => panic!("folder picker enabled"),
                _ => {}
            }
        }
    }
    assert!(disabled);
}
