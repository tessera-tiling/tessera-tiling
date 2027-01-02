// SPDX-License-Identifier: GPL-3.0-or-later
//! The core hands a library the text it shows and the choice it marks, so a library invents no
//! default: the HUD's spoken line, the recorder's prompt and a single-choice menu's mark.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudMessage, HudNotice, spoken_text};
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::pages::shortcuts::page;
use tessera_ui::preferences::sections::describe_command_shortcuts;
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::tray::{TrayAction, TrayMenuItem};
use tessera_ui::view_model::ShortcutsState;

fn english() -> Localizer {
    Localizer::with_locale("en")
}

fn options() -> Vec<(String, TrayAction)> {
    vec![
        ("Grid".to_owned(), TrayAction::SelectLayout(LayoutId::Grid)),
        ("Bsp".to_owned(), TrayAction::SelectLayout(LayoutId::Bsp)),
        ("Tall".to_owned(), TrayAction::SelectLayout(LayoutId::Tall)),
    ]
}

/// The announcement a screen reader speaks is the text of the root: every notice names it.
#[test]
fn every_hud_notice_speaks_its_summary() {
    let en = english();
    let notices = [
        HudNotice::layout_card(LayoutId::Grid, Some("DP-1"), Some(3), &en),
        HudNotice::layout_card(LayoutId::Tall, None, None, &en),
        HudNotice::new(HudMessage::PermissionRevoked, &en),
        HudNotice::told(
            tessera_ui::toolkit::component::Level::Info,
            "Could not save the rule",
        ),
    ];
    for notice in &notices {
        let tree = Hud::tree(notice);
        assert!(tree.root().text.is_some(), "the HUD root carries the line");
        let spoken = spoken_text(&tree, &en);
        assert!(!spoken.is_empty());
        let root = tree.root().text.as_ref().expect("checked above");
        assert_eq!(spoken, root.resolve(&en));
    }
}

fn recorders<'a>(node: &'a TreeNode, found: &mut Vec<&'a TreeNode>) {
    if node.kind == NodeKind::ShortcutRecorder {
        found.push(node);
    }
    for child in &node.children {
        recorders(child, found);
    }
}

/// The prompt a recorder shows while it listens is the node's text: every recorder has one.
#[test]
fn every_shortcut_recorder_carries_its_prompt() {
    let model = PreferencesModel::new(&english());
    let rows = describe_command_shortcuts(&english(), &model);
    let content = NodeId::root(tessera_ui::toolkit::id::Surface::Preferences)
        .child("window")
        .child("content");
    let page = page(&content, &model, &rows, &ShortcutsState::default());
    let mut found = Vec::new();
    recorders(&page, &mut found);
    assert!(!found.is_empty(), "the page has a recorder per command");
    for recorder in found {
        assert!(recorder.text.is_some(), "{} has a prompt", recorder.id);
    }
}

/// A single-choice menu declares the chosen member, or none; a library copies it.
#[test]
fn a_single_choice_menu_declares_its_chosen_member() {
    let none = TrayMenuItem::radio_submenu("Layout", options(), 9);
    assert_eq!(none.chosen(), None);
    let second = TrayMenuItem::radio_submenu("Layout", options(), 1);
    assert_eq!(second.chosen(), Some(1));
}

/// The position counts among the choices, not among every child of the submenu.
#[test]
fn the_chosen_member_counts_among_the_choices() {
    let mut submenu = TrayMenuItem::radio_submenu("Layout", options(), 2);
    submenu
        .submenu
        .insert(0, TrayMenuItem::action("First", TrayAction::Quit));
    for choice in &mut submenu.choices {
        *choice += 1;
    }
    assert_eq!(submenu.chosen(), Some(2));
    assert_eq!(
        TrayMenuItem::action("Quit", TrayAction::Quit).chosen(),
        None
    );
}
