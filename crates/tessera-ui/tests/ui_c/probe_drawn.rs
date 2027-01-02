// SPDX-License-Identifier: GPL-3.0-or-later
//! Core side: `tessera_ui_test_support::test_support::DRAWN_PROBE` differs from `DrawnValues::DEFAULT` in every drawn
//! field, and the probe helper every provider library runs rejects a library that ignores a
//! drawn value or a structure.

use std::collections::HashSet;

use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::test_support::{assert_probe_changes_output, drawn_leaves};

#[test]
fn no_drawn_field_of_the_probe_equals_its_default() {
    let default = drawn_leaves(&DrawnValues::DEFAULT);
    let probe = drawn_leaves(&tessera_ui_test_support::test_support::DRAWN_PROBE);
    assert_eq!(default.len(), probe.len());
    let same: Vec<_> = default
        .iter()
        .zip(&probe)
        .filter(|(d, p)| {
            assert_eq!(d.0, p.0);
            d.1 == p.1
        })
        .map(|(d, _)| d.0)
        .collect();
    assert!(same.is_empty(), "probe equals default in {same:?}");
    assert_ne!(
        DrawnValues::DEFAULT,
        tessera_ui_test_support::test_support::DRAWN_PROBE
    );
}

#[test]
fn the_probe_gives_every_field_its_own_value() {
    let probe = drawn_leaves(&tessera_ui_test_support::test_support::DRAWN_PROBE);
    let mut seen = HashSet::new();
    for (path, value) in &probe {
        // A weight has a few steps only: it differs from its default, not from every field.
        let few = value == "true"
            || value == "false"
            || path.ends_with("weight")
            || path.starts_with("weights.");
        assert!(
            few || seen.insert(value),
            "{path} repeats the probe value {value}"
        );
    }
}

fn root() -> NodeId {
    NodeId::root(Surface::Secondary)
}

fn tree(kinds: &[(&'static str, NodeKind)]) -> Tree {
    let mut top = TreeNode::new(root(), NodeKind::Window);
    for (name, kind) in kinds {
        top.children.push(TreeNode::new(root().child(name), *kind));
    }
    Tree::new(top).unwrap()
}

/// A fake library: every node is a string of its kind, and a card also of its drawn radius.
fn fake(tree: &Tree, values: &DrawnValues) -> Vec<(NodeId, String)> {
    tree.nodes()
        .map(|node| {
            let drawn = if node.kind == NodeKind::Card {
                values.card.radius
            } else {
                0
            };
            (node.id.clone(), format!("{:?}:{drawn}", node.kind))
        })
        .collect()
}

#[test]
fn the_probe_helper_accepts_a_library_that_follows_structure_and_values() {
    let a = tree(&[("card", NodeKind::Card), ("page", NodeKind::Page)]);
    let b = tree(&[("page", NodeKind::Page), ("card", NodeKind::Card)]);
    let unchanged = [root(), root().child("page")];
    assert_probe_changes_output(fake, &a, &b, &unchanged);
}

#[test]
#[should_panic(expected = "ignores DrawnValues")]
fn the_probe_helper_rejects_a_library_that_ignores_a_drawn_value() {
    let a = tree(&[("card", NodeKind::Card)]);
    let b = tree(&[("page", NodeKind::Page)]);
    let ignores = |tree: &Tree, _: &DrawnValues| fake(tree, &DrawnValues::DEFAULT);
    assert_probe_changes_output(ignores, &a, &b, &[]);
}

#[test]
#[should_panic(expected = "same realized output")]
fn the_probe_helper_rejects_a_library_that_ignores_structure() {
    let a = tree(&[("card", NodeKind::Card)]);
    let b = tree(&[("page", NodeKind::Page)]);
    let flat = |tree: &Tree, values: &DrawnValues| {
        vec![(
            root(),
            format!("{}{}", values.card.radius, tree.nodes().count()),
        )]
    };
    assert_probe_changes_output(flat, &a, &b, &[]);
}
