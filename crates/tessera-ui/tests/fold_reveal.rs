// SPDX-License-Identifier: GPL-3.0-or-later
//! The one reveal path of the folds: a search hit on a control inside closed folds opens every
//! closed fold above it, and the page tree built again shows the control to the realizer.

use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::fold::{Fold, FoldState};
use tessera_ui::toolkit::id::{NodeId, Surface};

const DEEP: &str = "test.deep-row";
const SHALLOW: &str = "test.outer-row";
const TOP: &str = "test.top-row";
const INNER: &str = "test.inner";

fn page() -> NodeId {
    NodeId::root(Surface::Preferences).child("page")
}

/// A page with a row in the open, and an outer fold that holds a row and an inner fold with
/// a row; both folds start closed.
fn build(state: &FoldState) -> Tree {
    let page = page();
    let outer = page.keyed("fold", "outer");
    let inner = outer.keyed("fold", "inner");
    let fold = |id: &NodeId| {
        Fold::new(
            id.clone(),
            tessera_ui_test_support::adapters::unchecked_text("t"),
            tessera_ui_test_support::adapters::unchecked_text("s"),
            false,
        )
    };
    let row = |id: NodeId, anchor: &str| TreeNode::new(id, NodeKind::Group).with_anchor(anchor);
    let inner_node = fold(&inner)
        .node(state, vec![row(inner.child("row"), DEEP)])
        .with_anchor(INNER);
    let outer_node = fold(&outer).node(state, vec![row(outer.child("row"), SHALLOW), inner_node]);
    let root = TreeNode::new(page.clone(), NodeKind::Page)
        .with_child(row(page.child("row"), TOP))
        .with_child(outer_node);
    Tree::new(root).expect("the ids are unique and nested")
}

fn realized(tree: &Tree, anchor: &str) -> bool {
    let id = tree.node_of_anchor(anchor).map(|node| node.id.clone());
    id.is_some_and(|id| tree.realized_nodes(false).any(|node| node.id == id))
}

#[test]
fn a_hit_in_nested_closed_folds_opens_every_fold_above_it() {
    let mut state = FoldState::default();
    let tree = build(&state);
    assert!(!realized(&tree, DEEP));

    assert!(state.open_for_anchor(&tree, DEEP), "the tree changed");
    let tree = build(&state);
    let outer = page().keyed("fold", "outer");
    assert!(state.is_open(&outer, false));
    assert!(state.is_open(&outer.keyed("fold", "inner"), false));
    assert!(realized(&tree, DEEP), "the control has a peer now");
    assert!(realized(&tree, SHALLOW));
}

#[test]
fn a_hit_on_the_anchor_of_a_fold_opens_that_fold_and_every_fold_above_it() {
    let mut state = FoldState::default();
    assert!(state.open_for_anchor(&build(&state), INNER));
    let outer = page().keyed("fold", "outer");
    assert!(state.is_open(&outer, false));
    assert!(state.is_open(&outer.keyed("fold", "inner"), false));
}

#[test]
fn a_hit_in_the_outer_fold_leaves_the_inner_fold_closed() {
    let mut state = FoldState::default();
    assert!(state.open_for_anchor(&build(&state), SHALLOW));
    let tree = build(&state);
    assert!(realized(&tree, SHALLOW));
    assert!(!realized(&tree, DEEP));
}

#[test]
fn a_hit_that_is_already_visible_changes_nothing() {
    let mut state = FoldState::default();
    let tree = build(&state);
    assert!(!state.open_for_anchor(&tree, TOP), "no fold holds it");
    assert!(!state.open_for_anchor(&tree, "test.no-such-row"));
    assert_eq!(state, FoldState::default());

    assert!(state.open_for_anchor(&tree, DEEP));
    let tree = build(&state);
    assert!(
        !state.open_for_anchor(&tree, DEEP),
        "already revealed: nothing to open"
    );
}
