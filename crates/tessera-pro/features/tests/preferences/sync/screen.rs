// SPDX-License-Identifier: Elastic-2.0
//! Reading order of the shared Sync page, including its compact groups.

use super::{SyncPaneModel, content, model, pro_with_conflict, sync};
use tessera_i18n::Localizer;
use tessera_ui::preferences::{CustomLayoutRow, CustomLayoutStatus, PreferencesModel};
use tessera_ui::toolkit::component::{Tree, TreeNode};
use tessera_ui::toolkit::layout::{Axis, Compact};

fn words(model: &PreferencesModel) -> Vec<String> {
    fn read(node: &TreeNode, language: &Localizer, lines: &mut Vec<String>) {
        if let Some(text) = &node.text {
            lines.push(text.resolve(language).replace('\u{a0}', " "));
        }
        for child in &node.children {
            read(child, language, lines);
        }
    }
    tessera_pro::i18n::register();
    let tree = Tree::new(sync::page(&content(), model)).unwrap();
    let mut lines = Vec::new();
    read(tree.root(), &model.localizer(), &mut lines);
    lines
}

fn in_order(lines: &[String], expected: &[&str]) {
    let mut rest = lines.iter();
    for text in expected {
        assert!(
            rest.any(|line| line == text),
            "missing or misplaced {text} in {lines:?}"
        );
    }
}

#[test]
fn empty_folder_has_no_computers_or_sync_now() {
    let lines = words(&model(SyncPaneModel::default()));
    in_order(
        &lines,
        &[
            "Sync between computers",
            "Folder",
            "No folder chosen",
            "Sync starts when you choose a folder that your cloud service already copies, such as Syncthing, iCloud Drive or OneDrive.",
            "Choose folder…",
            "Goes to every computer",
            "Stays on this computer",
        ],
    );
    for absent in [
        "Computers",
        "Sync now",
        "Turn off",
        "Changed on both computers",
    ] {
        assert!(!lines.iter().any(|line| line == absent));
    }
}

#[test]
fn configured_folder_and_both_lists_read_in_order() {
    let model = model(SyncPaneModel {
        conflicts: vec![],
        ..pro_with_conflict()
    });
    let lines = words(&model);
    in_order(
        &lines,
        &[
            "Folder",
            "/home/ana/Sync/tessera",
            "Change folder…",
            "Turn off",
            "Computers",
            "laptop",
            "This computer · Up to date",
            "Sync now",
            "desktop · Linux",
            "Goes to every computer",
            "Layouts and cycle",
            "Window rules",
            "Gap between windows",
            "Shortcuts",
            "Base combination 1 becomes the right key on each system:",
            "Window sessions and context profiles",
            "Stays on this computer",
            "Monitors",
            "Which ones, and the layout of each",
            "Distance from screen edges",
            "The one of this computer and of each monitor",
            "Preferences style",
            "Each system has its own",
            "Arrange windows",
            "Turning it on or off here does not change the other computers",
            "Folder and file paths",
            "License key and agent permissions",
            "The folder holds your settings as plain, unencrypted files. Saved sessions name the applications you use.",
        ],
    );
    let tree = Tree::new(sync::page(&content(), &model)).unwrap();
    let lists = tree.get(&sync::page_id(&content()).child("lists")).unwrap();
    assert_eq!(lists.layout.axis, Axis::Horizontal);
    assert_eq!(lists.layout.compact, Compact::Stack);
}

#[test]
fn restoration_precedes_the_conflict_hint_and_both_sizes_have_units() {
    let mut data = pro_with_conflict();
    data.restored.push("layout.js".into());
    data.conflicts[0].key = "window-margin-size".into();
    in_order(
        &words(&model(data)),
        &[
            "Sync between computers",
            "These files or folders were missing, so Tessera brought back what it last synced.",
            "layout.js",
            "Changed on both computers",
            "Nothing was lost: until you choose, each computer keeps its own value. The other changes from both are already in.",
            "Gap between windows",
            "Here: 8 px",
            "desktop: 12 px",
            "Keep this one",
            "Use the one from desktop",
            "Folder",
            "Computers",
            "This computer · Your choice is needed on settings that changed on both",
            "Goes to every computer",
            "Stays on this computer",
        ],
    );
}

#[test]
fn cycle_names_use_the_locale_and_discovered_scripts_on_both_sides() {
    let mut data = pro_with_conflict();
    data.conflicts[0].key = "layouts".into();
    data.conflicts[0].local = Some(serde_json::json!(["tall", "wide"]));
    data.conflicts[0].remote = Some(serde_json::json!(["studio", "future", "tall"]));
    for (locale, expected) in [
        (
            "en",
            [
                "Your layout cycle",
                "Here: Main on left, Main on top",
                "desktop: Studio A, Unknown layout (future), Main on left",
            ],
        ),
        (
            "pt-BR",
            [
                "Seu ciclo de layouts",
                "Aqui: Principal à esquerda, Principal acima",
                "desktop: Studio A, Layout desconhecido (future), Principal à esquerda",
            ],
        ),
    ] {
        let mut model = PreferencesModel::new(&Localizer::with_locale(locale));
        tessera_ui::extension::set_page_state(&mut model, sync::SECTION, &data);
        model.layouts.custom_layouts.push(CustomLayoutRow {
            id: "studio".into(),
            name: "Studio A".into(),
            status: CustomLayoutStatus::Loads,
        });
        in_order(&words(&model), &expected);
    }
}

#[test]
fn a_missing_folder_offers_retry_before_the_path_and_pauses_sync_now() {
    let data = SyncPaneModel {
        unreachable: true,
        conflicts: vec![],
        ..pro_with_conflict()
    };
    in_order(
        &words(&model(data.clone())),
        &[
            "Tessera cannot find the folder",
            "Your settings still apply here. What you change goes to the folder when it returns.",
            "Look again",
            "Folder",
            "Out of reach",
            "Change folder…",
            "Turn off",
            "Computers",
            "This computer · Waiting for the folder",
        ],
    );
    let mut page = super::state(data);
    let id = page.page_id();
    assert!(!page.tree().get(&sync::now_id(&id)).unwrap().enabled);
    let retry = id.keyed("banner", "missing").child("action");
    assert!(page.tree().get(&retry).unwrap().enabled);
    assert_eq!(
        page.handle_event(&retry, super::Edit::Press),
        Some(vec![super::SyncEffect::Change(super::change(
            super::SyncChange::Now
        ))])
    );
}

#[test]
fn a_first_computer_shows_instructions_after_its_name() {
    let data = SyncPaneModel {
        machines: vec![],
        conflicts: vec![],
        ..pro_with_conflict()
    };
    in_order(
        &words(&model(data)),
        &[
            "Computers",
            "laptop",
            "This computer · Up to date",
            "No other computer yet",
            "On the other computer, also with Tessera Pro, choose this same folder.",
            "Goes to every computer",
        ],
    );
}

#[test]
fn a_malformed_cycle_has_a_readable_fallback_and_reports_hidden_characters() {
    let mut data = pro_with_conflict();
    data.conflicts[0].key = "layouts".into();
    data.conflicts[0].local = Some(serde_json::json!([]));
    data.conflicts[0].remote = Some(serde_json::json!([null, "ne\u{202e}w"]));
    in_order(
        &words(&model(data)),
        &[
            "Here: No layouts",
            "desktop: Unknown layout, Unknown layout (new)",
            "Characters that cannot be shown were left out here. The saved value keeps them.",
        ],
    );
}

#[test]
fn shortcuts_name_the_same_base_keys_on_each_system() {
    let mut data = model(SyncPaneModel::default());
    data.shortcuts.modifier_groups[0] = Some(vec!["option".into(), "command".into()]);
    in_order(
        &words(&data),
        &[
            "Shortcuts",
            "Base combination 1 becomes the right key on each system:",
            "macOS",
            "Option ⌥ + Command ⌘",
            "Windows",
            "Alt + Win",
            "Linux",
            "Alt + Super",
        ],
    );
}

/// `.folder-sync-keys`: a column for the systems and one for the keys, also in the narrow window.
#[test]
fn the_keys_of_every_system_start_in_one_column() {
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::layout::{Direction, Size, Viewport, solve};
    use tessera_ui_test_support::test_support::TestTable;

    tessera_pro::i18n::register();
    let mut data = model(SyncPaneModel::default());
    data.shortcuts.modifier_groups[0] = Some(vec!["option".into(), "command".into()]);
    let words = data.localizer();
    let tree = Tree::new(sync::page(&content(), &data)).unwrap();
    for width in [1120, 430] {
        let frames = solve(
            &tree,
            &TestTable,
            Viewport {
                size: Size { width, height: 780 },
                compact: width == 430,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |node, limit| {
                let text = node.text.as_ref().map(|text| text.resolve(&words));
                let long = text.map_or(0, |text| text.chars().count() as u32);
                Size {
                    width: limit.min(7 * long),
                    height: 16,
                }
            },
        );
        let rect = |wanted: &str| {
            let node = tree
                .nodes()
                .find(|node| {
                    node.text
                        .as_ref()
                        .is_some_and(|t| t.resolve(&words) == wanted)
                })
                .unwrap_or_else(|| panic!("no {wanted}"));
            let frame = frames.iter().find(|frame| frame.id == node.id);
            frame.expect("the text is laid out").rect
        };
        let lines = [
            ("macOS", "Option ⌥ + Command ⌘"),
            ("Windows", "Alt + Win"),
            ("Linux", "Alt + Super"),
        ]
        .map(|(system, keys)| (rect(system), rect(keys)));
        for (system, keys) in lines {
            assert_eq!(system.y, keys.y, "{width} px: one line for each system");
            assert!(system.x + system.width <= keys.x, "{width} px");
            assert_eq!(system.x, lines[0].0.x, "{width} px: the systems");
            assert_eq!(keys.x, lines[0].1.x, "{width} px: the keys");
        }
    }
}
