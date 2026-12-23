// SPDX-License-Identifier: GPL-3.0-or-later
//! What each entry of the tray menu does is declared on its node, so a library maps a click
//! to the action without a table of ids, and the layout choice carries its own marker.

use tessera_core::layout::LayoutId;
use tessera_ui::SectionId;
use tessera_ui::toolkit::component::{Tree, TreeNode};
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{TrayAction, TrayMenuModel};

fn model() -> TrayMenuModel {
    TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid, LayoutId::Bsp])
}

fn node<'a>(tree: &'a Tree, id: &str) -> &'a TreeNode {
    tree.nodes()
        .find(|node| node.id.to_string() == id)
        .unwrap_or_else(|| panic!("{id} is in the tree"))
}

#[test]
fn every_entry_that_acts_names_its_action() {
    let tree = tray_menu(&model());
    let action = |id: &str| node(&tree, id).action.clone();

    assert_eq!(action("tray/menu/organize"), Some(TrayAction::ToggleTiling));
    assert_eq!(action("tray/menu/reevaluate"), Some(TrayAction::Reevaluate));
    assert_eq!(
        action("tray/menu/preferences"),
        Some(TrayAction::OpenPreferences)
    );
    assert_eq!(
        action("tray/menu/help/about"),
        Some(TrayAction::OpenPage(SectionId::About))
    );
    assert_eq!(
        action("tray/menu/help/copy-report"),
        Some(TrayAction::CopyReport)
    );
    assert_eq!(
        action("tray/menu/help/reset-layouts"),
        Some(TrayAction::ResetLayouts)
    );
    assert_eq!(
        action("tray/menu/help/relaunch"),
        Some(TrayAction::Relaunch)
    );
    assert_eq!(action("tray/menu/quit"), Some(TrayAction::Quit));
}

#[test]
fn what_only_shows_or_opens_a_submenu_acts_on_nothing() {
    let tree = tray_menu(&model());
    for id in [
        "tray/menu/state",
        "tray/menu/separator-windows",
        "tray/menu/separator-quit",
        "tray/menu/layout",
        "tray/menu/help",
    ] {
        assert_eq!(node(&tree, id).action, None, "{id} acts on nothing");
    }
    assert_eq!(tree.root().action, None, "the menu itself acts on nothing");
}

#[test]
fn every_layout_option_names_the_layout_it_selects() {
    let tree = tray_menu(&model().with_custom_layouts(
        vec!["ripple".to_owned()],
        Some("ripple".to_owned()),
        tessera_ui::extension::FeatureGate::Available,
    ));
    let layout = node(&tree, "tray/menu/layout");
    let actions: Vec<_> = layout
        .children
        .iter()
        .filter_map(|child| child.action.clone())
        .collect();
    assert_eq!(
        actions,
        [
            TrayAction::SelectLayout(LayoutId::Grid),
            TrayAction::SelectLayout(LayoutId::Bsp),
            TrayAction::SelectCustomLayout("ripple".to_owned()),
        ]
    );
}

#[test]
fn a_missing_grant_turns_organize_into_the_way_to_the_permissions_page() {
    let tree = tray_menu(&model().with_permission_missing(true));
    assert_eq!(
        node(&tree, "tray/menu/organize").action,
        Some(TrayAction::OpenPermissions)
    );
}

#[test]
fn the_layout_submenu_declares_its_choices() {
    let tree = tray_menu(&model());
    let layout = node(&tree, "tray/menu/layout");
    assert!(!layout.choices.is_empty(), "one layout is chosen at a time");
    for choice in &layout.choices {
        assert!(
            layout.children.iter().any(|child| &child.id == choice),
            "every declared choice is a child of the layout submenu"
        );
    }
    let others: Vec<_> = tree
        .nodes()
        .filter(|entry| !entry.choices.is_empty() && entry.id != layout.id)
        .collect();
    assert!(others.is_empty(), "no other entry declares choices");
}

#[test]
fn the_layout_children_are_only_its_choices() {
    let tree = tray_menu(&model());
    let layout = node(&tree, "tray/menu/layout");
    assert_eq!(layout.choices.len(), layout.children.len());
}

#[test]
fn a_greyed_layout_keeps_its_choices_and_children() {
    let tree = tray_menu(&model().with_permission_missing(true));
    let layout = node(&tree, "tray/menu/layout");
    assert!(!layout.enabled);
    assert!(!layout.choices.is_empty());
    assert!(
        layout
            .choices
            .iter()
            .all(|choice| { layout.children.iter().any(|child| &child.id == choice) })
    );
    assert!(
        layout
            .children
            .iter()
            .all(|child| layout.choices.contains(&child.id))
    );
}
