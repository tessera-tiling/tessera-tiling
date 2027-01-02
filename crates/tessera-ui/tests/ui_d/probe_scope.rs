// SPDX-License-Identifier: GPL-3.0-or-later
//! `probe_scope`: what the probe cannot move is left out by a rule read from the tree and the
//! readings, so no library names it as an exception: the root and a node not presented are
//! dropped, a node the system places loses only its position. Every other check still holds.

use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Rect;
use tessera_ui_test_support::conformance::{Realized, unchanged_by_probe};
use tessera_ui_test_support::test_support::probe_scope;

fn rect(x: u32, width: u32) -> Rect {
    Rect {
        x,
        y: 0,
        width,
        height: if width == 0 { 0 } else { 20 },
    }
}

fn reading(id: &NodeId, rect: Rect) -> Realized<u32> {
    Realized {
        id: id.clone(),
        rect,
        drawn: 1,
        draws: false,
    }
}

/// A window with a dialog (holding a question), a search popup and a button.
fn tree() -> (Tree, [NodeId; 5]) {
    let window = NodeId::root(Surface::Preferences).child("window");
    let dialog = window.child("dialog");
    let question = dialog.child("question");
    let popup = window.child("popup");
    let button = window.child("button");
    let tree = Tree::new(
        TreeNode::new(window.clone(), NodeKind::Window)
            .with_child(
                TreeNode::new(dialog.clone(), NodeKind::Dialog)
                    .with_child(TreeNode::new(question.clone(), NodeKind::Question)),
            )
            .with_child(TreeNode::new(popup.clone(), NodeKind::SearchPopup))
            .with_child(TreeNode::new(button.clone(), NodeKind::Button)),
    )
    .expect("a nested tree");
    (tree, [window, dialog, question, popup, button])
}

#[test]
fn the_root_and_a_node_not_presented_are_dropped() {
    let (tree, ids) = tree();
    let [window, _, _, popup, button] = &ids;
    // The probe moved the button; the root reads the same, and the popup is closed (an empty
    // rect both times).
    let before = vec![
        reading(window, rect(0, 100)),
        reading(popup, rect(0, 0)),
        reading(button, rect(0, 100)),
    ];
    let mut after = before.clone();
    after[2].rect = rect(50, 100);

    let unscoped = unchanged_by_probe(&before, &after, &[]);
    assert_eq!(
        unscoped.len(),
        2,
        "unscoped, the probe names the root and the popup"
    );

    let (before, after) = probe_scope(&tree, &before, &after);
    assert!(unchanged_by_probe(&before, &after, &[]).is_empty());
    assert_eq!(before.len(), 1, "only the button is held");
}

#[test]
fn a_system_placed_node_is_held_to_its_size_but_not_its_position() {
    let (tree, ids) = tree();
    let [_, dialog, question, ..] = &ids;
    let before = vec![
        reading(dialog, rect(0, 100)),
        reading(question, rect(0, 100)),
    ];
    // The system moved both. The dialog's size followed the probe; the question's size did not
    // (a window that ignores the node's layout).
    let after = vec![
        reading(dialog, rect(30, 140)),
        reading(question, rect(30, 100)),
    ];

    let (before, after) = probe_scope(&tree, &before, &after);

    let kept = unchanged_by_probe(&before, &after, &[]);
    assert_eq!(kept.iter().map(|r| &r.id).collect::<Vec<_>>(), [question]);
}

#[test]
fn a_system_placed_node_that_only_moved_is_reported() {
    let (tree, ids) = tree();
    let [_, dialog, ..] = &ids;
    let before = vec![reading(dialog, rect(0, 100))];
    let after = vec![reading(dialog, rect(30, 100))];
    assert!(
        unchanged_by_probe(&before, &after, &[]).is_empty(),
        "unscoped, the move counts"
    );

    let (before, after) = probe_scope(&tree, &before, &after);

    assert_eq!(unchanged_by_probe(&before, &after, &[]).len(), 1);
}

#[test]
fn a_node_that_is_presented_and_does_not_move_is_still_named() {
    let (tree, ids) = tree();
    let [.., popup, button] = &ids;
    let before = vec![reading(popup, rect(0, 100)), reading(button, rect(0, 100))];
    let (before, after) = probe_scope(&tree, &before, &before.clone());

    let kept = unchanged_by_probe(&before, &after, &[]);
    assert_eq!(
        kept.iter().map(|r| &r.id).collect::<Vec<_>>(),
        [popup, button]
    );
}
