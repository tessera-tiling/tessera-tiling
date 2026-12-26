// SPDX-License-Identifier: GPL-3.0-or-later
//! The diff by node id: a node whose kind changed gets another peer, not an update.

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{
    ChoiceOption, Level, NodeKind, NodeState, NumberState, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_test_support::test_support::{Call, RecordingFactory};

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn control() -> NodeId {
    window().child("control")
}

fn option() -> NodeId {
    control().child("option")
}

fn tree_of(kind: NodeKind) -> Tree {
    let control =
        TreeNode::new(control(), kind).with_child(TreeNode::new(option(), NodeKind::Switch));
    let root = TreeNode::new(window(), NodeKind::Window).with_child(control);
    Tree::new(root).expect("the ids are unique and nested")
}

fn number(value: u32) -> NodeState {
    NodeState::Number(NumberState {
        value,
        low: 0,
        high: 10,
        step: 1,
        draft: None,
    })
}

fn realize(realizer: &mut Realizer<RecordingFactory>, kind: NodeKind) {
    realizer
        .realize(
            &tree_of(kind),
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("a tree realizes with container placement");
}

#[test]
fn a_kind_change_replaces_the_node_and_its_subtree() {
    let mut realizer = Realizer::new(RecordingFactory::default());
    realize(&mut realizer, NodeKind::Radio);
    let first = realizer.factory().calls();
    let peer_of = |calls: &[Call], wanted: &NodeId| {
        calls.iter().find_map(|call| match call {
            Call::Create { peer, id, .. } if id == wanted => Some(*peer),
            _ => None,
        })
    };
    let old_control = peer_of(&first, &control()).expect("control created");
    let old_option = peer_of(&first, &option()).expect("option created");

    realize(&mut realizer, NodeKind::Choice);
    let calls = realizer.factory().calls().split_off(first.len());

    assert!(
        matches!(&calls[0], Call::Remove { peer, id } if *id == option() && *peer == old_option)
    );
    assert!(
        matches!(&calls[1], Call::Remove { peer, id } if *id == control() && *peer == old_control)
    );
    assert!(
        matches!(&calls[2], Call::Create { id, kind: NodeKind::Choice, .. } if *id == control())
    );
    assert!(matches!(&calls[3], Call::Update { id, .. } if *id == control()));
    assert!(matches!(&calls[4], Call::Create { id, .. } if *id == option()));
    assert!(matches!(&calls[5], Call::Update { id, .. } if *id == option()));
    assert_eq!(
        calls.len(),
        6,
        "no update on a peer of another kind, only on the new one: {calls:?}"
    );
    let new_control = peer_of(&calls, &control()).expect("control recreated");
    assert!(new_control != old_control && new_control != old_option);
}

#[test]
fn the_same_kind_updates_in_place() {
    let mut realizer = Realizer::new(RecordingFactory::default());
    realize(&mut realizer, NodeKind::Radio);
    let before = realizer.factory().calls().len();
    realize(&mut realizer, NodeKind::Radio);
    assert_eq!(realizer.factory().calls().len(), before);
}

fn picker(keys: &[&str], selected: Option<usize>) -> Tree {
    let choice = TreeNode::new(control(), NodeKind::Choice).with_options(
        keys.iter().map(|&key| ChoiceOption {
            key: key.to_owned(),
            text: TextRef::new(tessera_i18n::ids::UI_TAB_RULES),
            accessible_name: None,
        }),
        selected,
    );
    Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(choice))
        .expect("the ids are unique and nested")
}

fn realize_tree(realizer: &mut Realizer<RecordingFactory>, tree: &Tree) {
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("a tree realizes with container placement");
}

#[test]
fn changing_symbol_ink_updates_the_existing_diagram() {
    use tessera_ui::toolkit::component::{Symbol, SymbolInk};

    let tree = |brand| {
        let symbol = TreeNode::new(control(), NodeKind::Diagram).with_symbol(Symbol::Target);
        let symbol = if brand {
            symbol.with_symbol_ink(SymbolInk::Brand)
        } else {
            symbol
        };
        Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(symbol)).unwrap()
    };
    let mut realizer = Realizer::new(RecordingFactory::default());
    realize_tree(&mut realizer, &tree(false));
    let before = realizer.factory().calls().len();
    realize_tree(&mut realizer, &tree(true));
    let calls = realizer.factory().calls().split_off(before);
    assert!(
        calls
            .iter()
            .any(|call| matches!(call, Call::Update { id, .. } if *id == control()))
    );
}

#[test]
fn a_changed_selection_or_option_set_updates_the_choice_in_place_and_an_equal_one_does_not() {
    let mut realizer = Realizer::new(RecordingFactory::default());
    realize_tree(&mut realizer, &picker(&["a", "b"], Some(0)));
    let seen = realizer.factory().calls().len();
    let peer = realizer
        .factory()
        .calls()
        .iter()
        .find_map(|call| match call {
            Call::Create { peer, id, .. } if *id == control() => Some(*peer),
            _ => None,
        })
        .expect("the choice was created");

    realize_tree(&mut realizer, &picker(&["a", "b"], Some(0)));
    assert_eq!(realizer.factory().calls().len(), seen, "nothing changed");

    for (keys, selected) in [
        (vec!["a", "b"], Some(1)),
        (vec!["a", "b", "c"], Some(1)),
        (vec!["a", "b", "c"], None),
    ] {
        let before = realizer.factory().calls().len();
        realize_tree(&mut realizer, &picker(&keys, selected));
        let calls = realizer.factory().calls().split_off(before);
        assert!(
            matches!(
                calls.as_slice(),
                [Call::Update { peer: updated, id, selected: now, options, .. }]
                    if *updated == peer
                        && *id == control()
                        && *now == selected
                        && options.len() == keys.len()
            ),
            "{calls:?}"
        );
    }
}

fn notice(level: Level) -> Tree {
    let banner = TreeNode::new(control(), NodeKind::Banner).with_level(level);
    Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(banner))
        .expect("the ids are unique and nested")
}

#[test]
fn a_changed_level_updates_the_notice_in_place_and_an_equal_one_calls_nothing() {
    let mut realizer = Realizer::new(RecordingFactory::default());
    realize_tree(&mut realizer, &notice(Level::Info));
    let seen = realizer.factory().calls().len();
    let peer = realizer
        .factory()
        .calls()
        .iter()
        .find_map(|call| match call {
            Call::Create { peer, id, .. } if *id == control() => Some(*peer),
            _ => None,
        })
        .expect("the banner was created");

    realize_tree(&mut realizer, &notice(Level::Info));
    assert_eq!(realizer.factory().calls().len(), seen, "nothing changed");

    realize_tree(&mut realizer, &notice(Level::Failure));
    let calls = realizer.factory().calls().split_off(seen);
    assert!(
        matches!(
            calls.as_slice(),
            [Call::Update { peer: updated, id, .. }] if *updated == peer && *id == control()
        ),
        "{calls:?}"
    );
}

fn control_with(enabled: bool, state: NodeState) -> Tree {
    let node = TreeNode::new(control(), NodeKind::Entry)
        .with_enabled(enabled)
        .with_state(state);
    Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(node))
        .expect("the ids are unique and nested")
}

#[test]
fn a_changed_value_or_enabled_updates_the_control_in_place_and_an_equal_one_calls_nothing() {
    let mut realizer = Realizer::new(RecordingFactory::default());
    realize_tree(
        &mut realizer,
        &control_with(true, NodeState::Text("a".into())),
    );
    let peer = realizer
        .factory()
        .calls()
        .iter()
        .find_map(|call| match call {
            Call::Create { peer, id, .. } if *id == control() => Some(*peer),
            _ => None,
        })
        .expect("the entry was created");

    let mut shown = (true, NodeState::Text("a".into()));
    for (enabled, state) in [
        (true, NodeState::Text("a".into())),
        (true, NodeState::Text("b".into())),
        (false, NodeState::Text("b".into())),
        (false, number(3)),
        (false, number(3)),
        (false, number(4)),
        (false, NodeState::Checked(false)),
        (false, NodeState::Checked(true)),
        (true, NodeState::Checked(true)),
        (true, NodeState::None),
    ] {
        let before = realizer.factory().calls().len();
        realize_tree(&mut realizer, &control_with(enabled, state.clone()));
        let calls = realizer.factory().calls().split_off(before);
        if (enabled, &state) == (shown.0, &shown.1) {
            assert!(calls.is_empty(), "{enabled} {state:?}: {calls:?}");
        } else {
            assert!(
                matches!(
                    calls.as_slice(),
                    [Call::Update { peer: updated, id, .. }]
                        if *updated == peer && *id == control()
                ),
                "{enabled} {state:?}: {calls:?}"
            );
        }
        shown = (enabled, state);
    }
}

#[test]
fn a_created_peer_is_updated_with_its_node_before_the_next_patch() {
    let mut realizer = Realizer::new(RecordingFactory::default());
    realize_tree(&mut realizer, &picker(&["a", "b"], Some(1)));
    let calls = realizer.factory().calls();
    let creates = calls
        .iter()
        .filter(|call| matches!(call, Call::Create { .. }))
        .count();
    assert_eq!(creates, 2, "{calls:?}");
    for pair in calls.chunks(2) {
        assert!(
            matches!(
                pair,
                [
                    Call::Create { peer, id, text, options, selected, state, .. },
                    Call::Update { peer: updated, id: updated_id, text: now_text, options: now_options, selected: now_selected, state: now_state },
                ] if updated == peer
                    && updated_id == id
                    && now_text == text
                    && now_options == options
                    && now_selected == selected
                    && now_state == state
            ),
            "{calls:?}"
        );
    }
}

fn row(key: &str) -> TreeNode {
    TreeNode::new(window().keyed("row", key), NodeKind::Switch)
}

fn rows(keys: &[&str]) -> Tree {
    Tree::new(
        TreeNode::new(window(), NodeKind::Window).with_children(keys.iter().map(|key| row(key))),
    )
    .expect("the ids are unique and nested")
}

#[test]
fn a_moved_peer_is_placed_where_a_create_would_place_it() {
    let target = rows(&["b", "c", "a"]);
    let mut fresh = Realizer::new(RecordingFactory::default());
    realize_tree(&mut fresh, &target);
    let created_at = |id: &NodeId| {
        fresh.factory().calls().iter().find_map(|call| match call {
            Call::Create {
                id: made, index, ..
            } if made == id => Some(*index),
            _ => None,
        })
    };

    let mut patched = Realizer::new(RecordingFactory::default());
    realize_tree(&mut patched, &rows(&["a", "b", "c"]));
    let before = patched.factory().calls().len();
    realize_tree(&mut patched, &target);
    let moves: Vec<_> = patched
        .factory()
        .calls()
        .split_off(before)
        .into_iter()
        .filter_map(|call| match call {
            Call::Move { id, index, .. } => Some((id, index)),
            _ => None,
        })
        .collect();
    assert!(!moves.is_empty(), "the reorder moves a peer");
    for (id, index) in moves {
        assert_eq!(Some(index), created_at(&id), "{id:?}");
    }
}
