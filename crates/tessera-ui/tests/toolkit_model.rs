// SPDX-License-Identifier: GPL-3.0-or-later
//! The neutral node model every surface shares: the reference tree covers every node kind, ids
//! are stable and unique, nodes carry catalog ids and never text, and the profile rule is one.

use std::collections::BTreeSet;

use strum::IntoEnumIterator;
use tessera_i18n::catalog_ids;
use tessera_ui::PreferencesChange;
use tessera_ui::TrayAction;
use tessera_ui::toolkit::component::{NodeKind, Role, TextArg, TextRef, Tree, TreeError, TreeNode};
use tessera_ui::toolkit::event::{NoticeEvent, UiEvent};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui_test_support::test_support::restructured;

/// A preview beside the name it pictures says nothing the name does not: the tree marks it
/// decorative once, so no library decides on its own to hide it from assistive technology.
#[test]
fn a_node_is_spoken_unless_the_tree_marks_it_decorative() {
    let id = NodeId::root(Surface::Preferences).child("preview");
    assert!(!TreeNode::new(id.clone(), NodeKind::Preview).decorative);
    assert!(
        TreeNode::new(id, NodeKind::Preview)
            .with_decorative(true)
            .decorative
    );
}

#[test]
fn the_reference_trees_hold_a_node_of_every_kind() {
    let trees = reference_trees();
    let present: BTreeSet<String> = trees
        .iter()
        .flat_map(Tree::nodes)
        .map(|node| format!("{:?}", node.kind))
        .collect();
    let missing: Vec<String> = NodeKind::iter()
        .map(|kind| format!("{kind:?}"))
        .filter(|kind| !present.contains(kind))
        .collect();
    assert!(missing.is_empty(), "no reference node for {missing:?}");
}

#[test]
fn every_surface_has_a_reference_tree() {
    let covered: BTreeSet<Surface> = reference_trees()
        .iter()
        .map(|tree| tree.root().id.surface())
        .collect();
    assert_eq!(covered, Surface::iter().collect());
}

#[test]
fn two_builds_of_the_same_state_give_the_same_ids() {
    let first: Vec<NodeId> = reference_trees()
        .iter()
        .flat_map(Tree::nodes)
        .map(|node| node.id.clone())
        .collect();
    let second: Vec<NodeId> = reference_trees()
        .iter()
        .flat_map(Tree::nodes)
        .map(|node| node.id.clone())
        .collect();
    assert_eq!(first, second);
}

#[test]
fn ids_do_not_collide_across_trees() {
    let ids: Vec<String> = reference_trees()
        .iter()
        .flat_map(Tree::nodes)
        .map(|node| node.id.to_string())
        .collect();
    let unique: BTreeSet<&String> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len());
}

#[test]
fn a_keyed_id_does_not_depend_on_its_position_among_siblings() {
    let list = NodeId::root(Surface::Preferences).child("list");
    let before = list.keyed("row", "toggle-tiling");
    // The same row after another one was inserted ahead of it.
    let _inserted = list.keyed("row", "new-rule");
    let after = list.keyed("row", "toggle-tiling");
    assert_eq!(before, after);
    assert_ne!(before, list.keyed("row", "reevaluate"));
    assert_ne!(
        before,
        NodeId::root(Surface::Hud)
            .child("list")
            .keyed("row", "toggle-tiling")
    );
}

#[test]
fn a_tree_refuses_two_nodes_with_one_id() {
    let root = NodeId::root(Surface::Preferences).child("window");
    let row = root.keyed("row", "a");
    let tree = Tree::new(
        TreeNode::new(root, NodeKind::Window)
            .with_child(TreeNode::new(row.clone(), NodeKind::Switch))
            .with_child(TreeNode::new(row.clone(), NodeKind::Switch)),
    );
    assert_eq!(tree.unwrap_err(), TreeError::DuplicateId(row));
}

#[test]
fn a_tree_refuses_a_child_that_is_not_under_its_parent() {
    let root = NodeId::root(Surface::Preferences).child("window");
    let stray = NodeId::root(Surface::Preferences).child("elsewhere");
    let tree = Tree::new(
        TreeNode::new(root.clone(), NodeKind::Window)
            .with_child(TreeNode::new(stray.clone(), NodeKind::Page)),
    );
    assert_eq!(
        tree.unwrap_err(),
        TreeError::Detached {
            parent: root,
            child: stray
        }
    );
}

#[test]
fn a_tree_finds_a_node_by_id() {
    let trees = reference_trees();
    let tree = &trees[0];
    for node in tree.nodes() {
        assert_eq!(tree.get(&node.id).map(|found| &found.id), Some(&node.id));
    }
    assert!(
        tree.get(&NodeId::root(Surface::Tray).child("absent"))
            .is_none()
    );
}

#[test]
fn every_text_is_a_catalog_id_never_copy() {
    let catalog = catalog_ids();
    fn check(text: &TextRef, catalog: &BTreeSet<String>, owner: &NodeId) {
        assert!(
            catalog.contains(&text.id),
            "{owner} names `{}`, which is not a catalog id",
            text.id
        );
        for (_, arg) in &text.args {
            if let TextArg::Text(inner) = arg {
                check(inner, catalog, owner);
            }
        }
    }
    for tree in reference_trees() {
        for node in tree.nodes() {
            if let Some(text) = &node.text {
                check(text, catalog, &node.id);
            }
        }
    }
}

#[test]
fn every_reference_node_uses_the_core_role_for_its_kind() {
    for tree in reference_trees() {
        for node in tree.nodes() {
            assert_eq!(
                node.role,
                TreeNode::new(node.id.clone(), node.kind).role,
                "{} has role unrelated to its kind",
                node.id
            );
        }
    }
}

#[test]
fn a_view_model_receives_only_neutral_events() {
    let events = [
        UiEvent::from(PreferencesChange::SetHudDuration(900)),
        UiEvent::from(TrayAction::ToggleTiling),
        UiEvent::Notification(NoticeEvent::Dismissed),
        UiEvent::Hud(NoticeEvent::Activated),
    ];
    assert_eq!(
        events[0],
        UiEvent::Preferences(PreferencesChange::SetHudDuration(900))
    );
    assert_eq!(events[1], UiEvent::Tray(TrayAction::ToggleTiling));
}

struct FewAtThree;

impl Profile for FewAtThree {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = (NodeKind, bool);
    const FEW_OPTIONS: usize = 3;

    fn role(kind: NodeKind) -> Self::Role {
        (kind, false)
    }

    fn sidebar_role() -> Self::Role {
        (NodeKind::Sidebar, true)
    }
}

#[test]
fn a_single_choice_is_a_radio_group_up_to_the_threshold_and_a_popup_past_it() {
    assert_eq!(FewAtThree::single_choice_role(1).0, NodeKind::Radio);
    assert_eq!(FewAtThree::single_choice_role(3).0, NodeKind::Radio);
    assert_eq!(FewAtThree::single_choice_role(4).0, NodeKind::Choice);
    assert_eq!(FewAtThree::single_choice_role(40).0, NodeKind::Choice);
    assert_eq!(FewAtThree::sidebar_role(), (NodeKind::Sidebar, true));
}

#[test]
fn the_reference_notification_is_the_conflict_summary() {
    let tree = reference_trees()
        .into_iter()
        .find(|tree| tree.root().kind == NodeKind::Notification)
        .expect("the reference has a notification");
    let text = tree.root().text.as_ref().expect("a text");
    assert_eq!(text.id, "ui-debug-conflicts-count");
    assert_eq!(text.args, [("count", TextArg::Count(3))]);
}

#[test]
fn no_footer_of_the_reference_is_a_button() {
    for tree in reference_trees() {
        for footer in tree.nodes().filter(|node| node.kind == NodeKind::Footer) {
            assert_ne!(footer.role, Role::Button, "{} labels its dialog", footer.id);
        }
    }
}

/// The three drawing nodes carry what the core's builders give them, and the second reference
/// tree changes that data, so the probe holds each to its drawn values.
#[test]
fn the_reference_drawing_nodes_carry_their_data_and_restructured_changes_it() {
    let tree = reference_trees().swap_remove(0);
    let second = restructured(&tree);
    let of = |tree: &Tree, kind: NodeKind| {
        tree.nodes()
            .find(|node| node.kind == kind)
            .unwrap_or_else(|| panic!("no {kind:?} node"))
            .clone()
    };

    let (preview, diagram) = (of(&tree, NodeKind::Preview), of(&tree, NodeKind::Diagram));
    assert!(preview.preview.is_some(), "the preview has no frame");
    assert!(diagram.diagram.is_some(), "the diagram has no grid");
    let board = of(&tree, NodeKind::AreaBoard);
    assert!(
        board
            .children
            .iter()
            .any(|card| card.kind == NodeKind::Card),
        "the board has no area card"
    );
    assert_ne!(preview.preview, of(&second, NodeKind::Preview).preview);
    assert_ne!(diagram.diagram, of(&second, NodeKind::Diagram).diagram);
}
