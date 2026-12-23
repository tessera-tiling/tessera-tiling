// SPDX-License-Identifier: GPL-3.0-or-later
//! The helper every provider library calls in its `probe` test: a library whose
//! native tree follows the core (positions from the resolver, drawn values from
//! `DrawnValues`) passes; one that keeps a native position or value fails, naming the node.

use std::collections::HashMap;

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Direction, Size, Viewport, solve};
use tessera_ui::toolkit::native_exceptions::ExceptionClass;
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, Realized, assert_probe_follows, realized_from_inventory,
    unchanged_by_probe,
};
use tessera_ui_test_support::test_support::restructured;

use tessera_ui_test_support::test_support::TestTable as Table;

const VIEWPORT: Viewport = Viewport {
    size: Size {
        width: 800,
        height: 600,
    },
    compact: false,
};

fn measure(_: &TreeNode, width: u32) -> Size {
    Size {
        width: width.min(120),
        height: 20,
    }
}

struct Inventory(HashMap<NodeId, PeerFacts<String>>);

impl PeerInventory for Inventory {
    type Role = String;
    fn peer(&self, id: &NodeId) -> Option<PeerFacts<String>> {
        self.0.get(id).cloned()
    }
    fn viewport(&self) -> Viewport {
        VIEWPORT
    }
    fn drawn(&self) -> &DrawnValues {
        &DrawnValues::DEFAULT
    }
    fn measure(&self, node: &TreeNode, width: u32) -> Size {
        measure(node, width)
    }
    fn tolerance(&self) -> u32 {
        0
    }
    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

/// A library that follows the core: it places every node where the resolver says and draws
/// every node from the card radius of `values`.
fn faithful(tree: &Tree, values: &DrawnValues) -> Vec<Realized<u32>> {
    let rects: HashMap<_, _> = solve(
        tree,
        &Table,
        VIEWPORT,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure,
    )
    .into_iter()
    .map(|frame| (frame.id, frame.rect))
    .collect();
    let inventory = Inventory(
        rects
            .iter()
            .map(|(id, rect)| {
                let facts = PeerFacts {
                    role: String::new(),
                    accessible_name: String::new(),
                    rect: *rect,
                    state: tree.get(id).expect("a frame has a node").state.clone(),
                    selected: None,
                    enabled: true,
                };
                (id.clone(), facts)
            })
            .collect(),
    );
    realized_from_inventory(tree, &inventory, |_| values.card.radius)
}

fn reads() -> (Vec<Realized<u32>>, Vec<Realized<u32>>) {
    let tree = reference_trees().swap_remove(0);
    let other = restructured(&tree);
    (
        faithful(&tree, &DrawnValues::DEFAULT),
        faithful(&other, &tessera_ui_test_support::test_support::DRAWN_PROBE),
    )
}

#[test]
fn the_second_reference_tree_changes_the_size_rule_of_every_node() {
    for tree in reference_trees() {
        let other = restructured(&tree);
        for node in tree.nodes() {
            let turned = other.get(&node.id).expect("the ids do not change");
            assert_ne!(
                node.layout.size, turned.layout.size,
                "{:?} keeps its size rule",
                node.id
            );
        }
    }
}

#[test]
fn the_second_reference_tree_moves_every_node_but_the_root() {
    let tree = reference_trees().swap_remove(0);
    let other = restructured(&tree);
    let place = |tree: &Tree| {
        solve(
            tree,
            &Table,
            VIEWPORT,
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            measure,
        )
    };
    let after = place(&other);
    let kept: Vec<_> = place(&tree)
        .into_iter()
        .filter(|frame| {
            after
                .iter()
                .any(|f| f.id == frame.id && f.rect == frame.rect)
        })
        .map(|frame| frame.id)
        .collect();
    assert_eq!(kept, [tree.root().id.clone()]);
}

#[test]
fn a_library_that_follows_the_core_passes() {
    let (before, after) = reads();
    assert_probe_follows(&before, &after, &[]);
}

#[test]
fn a_library_that_keeps_a_native_value_fails_and_names_the_node() {
    let (before, mut after) = reads();
    let kept = after
        .iter()
        .position(|r| r.id.to_string().ends_with("sidebar"))
        .expect("the preferences tree has a sidebar");
    let before_kept = before.iter().find(|r| r.id == after[kept].id).unwrap();
    after[kept] = before_kept.clone();
    let id = after[kept].id.clone();
    let unchanged = unchanged_by_probe(&before, &after, &[]);
    assert_eq!(unchanged.iter().map(|r| &r.id).collect::<Vec<_>>(), [&id]);
    let panic = std::panic::catch_unwind(|| assert_probe_follows(&before, &after, &[]))
        .expect_err("a kept native value must fail");
    let message = panic.downcast_ref::<String>().expect("a formatted message");
    assert!(message.contains(&id.to_string()), "{message}");
}

/// A node that draws from `DrawnValues` and moved: it is the case the place-or-value rule let
/// through, because the move alone made the node differ.
fn moved_drawing_node(before: &[Realized<u32>], after: &[Realized<u32>]) -> usize {
    after
        .iter()
        .position(|now| {
            let then = before.iter().find(|r| r.id == now.id).unwrap();
            now.draws && then.rect != now.rect
        })
        .expect("a drawing node of the reference tree moves under `restructured`")
}

#[test]
fn a_native_value_kept_on_a_node_that_moved_fails_and_names_the_node() {
    let (before, mut after) = reads();
    let kept = moved_drawing_node(&before, &after);
    after[kept].drawn = before
        .iter()
        .find(|r| r.id == after[kept].id)
        .unwrap()
        .drawn;
    let id = after[kept].id.clone();
    let unchanged = unchanged_by_probe(&before, &after, &[]);
    assert_eq!(unchanged.iter().map(|r| &r.id).collect::<Vec<_>>(), [&id]);
    let panic = std::panic::catch_unwind(|| assert_probe_follows(&before, &after, &[]))
        .expect_err("a kept native value on a moved node must fail");
    let message = panic.downcast_ref::<String>().expect("a formatted message");
    assert!(message.contains(&id.to_string()), "{message}");
}

#[test]
fn a_node_that_draws_nothing_from_the_values_may_keep_its_drawn_value_when_it_moves() {
    let (before, mut after) = reads();
    let plain = after
        .iter()
        .position(|now| !now.draws && before.iter().any(|r| r.id == now.id && r.rect != now.rect))
        .expect("a plain node moves under `restructured`");
    after[plain].drawn = before
        .iter()
        .find(|r| r.id == after[plain].id)
        .unwrap()
        .drawn;
    assert_probe_follows(&before, &after, &[]);
}

#[test]
fn the_drawing_kinds_are_the_ones_the_drawn_values_name() {
    use tessera_ui::toolkit::component::NodeKind;
    use tessera_ui_test_support::conformance::draws_drawn_values;
    for kind in [
        NodeKind::Card,
        NodeKind::Chip,
        NodeKind::Diagram,
        NodeKind::Preview,
        NodeKind::Toast,
        NodeKind::Hud,
    ] {
        assert!(draws_drawn_values(kind), "{kind:?}");
    }
    assert!(!draws_drawn_values(NodeKind::Page));
}

#[test]
fn a_kept_value_that_is_a_named_exception_passes() {
    let (before, mut after) = reads();
    let kept = after
        .iter()
        .position(|r| r.id.to_string().ends_with("sidebar"))
        .expect("the preferences tree has a sidebar");
    after[kept] = before
        .iter()
        .find(|r| r.id == after[kept].id)
        .unwrap()
        .clone();
    let exempt = [(after[kept].id.clone(), ExceptionClass::E1)];
    assert_probe_follows(&before, &after, &exempt);
}

#[test]
fn a_library_that_ignores_the_drawn_values_fails() {
    let tree = reference_trees().swap_remove(0);
    let before = faithful(&tree, &DrawnValues::DEFAULT);
    // The same tree, so every place stays: only the drawn values can tell.
    let ignores = faithful(&tree, &DrawnValues::DEFAULT);
    assert_eq!(
        unchanged_by_probe(&before, &ignores, &[]).len(),
        before.len()
    );
    let follows = faithful(&tree, &tessera_ui_test_support::test_support::DRAWN_PROBE);
    assert!(unchanged_by_probe(&before, &follows, &[]).is_empty());
}

#[test]
#[should_panic(expected = "read back no node")]
fn an_empty_read_back_fails() {
    assert_probe_follows::<u32>(&[], &[], &[]);
}
