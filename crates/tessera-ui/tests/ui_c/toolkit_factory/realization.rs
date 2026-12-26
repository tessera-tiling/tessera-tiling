// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn realize_calls_the_factory_once_per_node_in_tree_order() {
    let tree = tree_of(&[("a", 1), ("b", 2)]);
    let mut realizer = realizer();

    realize(&mut realizer, &tree);

    assert_eq!(created(&realizer), nodes_of(&tree));
}

#[test]
fn every_node_kind_reaches_its_factory_method() {
    let root = window();
    let tree = Tree::new(TreeNode::new(root.clone(), NodeKind::Window).with_children(
        NodeKind::iter().map(|kind| TreeNode::new(root.keyed("node", format!("{kind:?}")), kind)),
    ))
    .expect("the ids are unique and nested");
    let mut realizer = realizer();

    realize(&mut realizer, &tree);

    let made = created(&realizer);
    assert_eq!(made, nodes_of(&tree));
    let kinds: HashSet<_> = made.into_iter().map(|(_, kind)| kind).collect();
    assert_eq!(kinds, NodeKind::iter().collect());
}

#[test]
fn every_reference_tree_realizes_one_peer_per_node_including_hud_tray_and_notification() {
    let mut kinds = HashSet::new();
    for tree in reference_trees() {
        let mut realizer = realizer();

        realize(&mut realizer, &tree);

        let made = created(&realizer);
        assert_eq!(made, nodes_of(&tree));
        kinds.extend(made.into_iter().map(|(_, kind)| kind));
    }
    for kind in [
        NodeKind::Hud,
        NodeKind::TrayMenu,
        NodeKind::MenuItem,
        NodeKind::Notification,
    ] {
        assert!(kinds.contains(&kind), "{kind:?} is in no reference tree");
    }
}

#[test]
fn the_factory_gets_the_text_in_the_localizer_s_language() {
    let tree = tree_of(&[("a", 2)]);
    let mut realizer = realizer();

    realize(&mut realizer, &tree);

    let texts: Vec<_> = realizer
        .factory()
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Create { id, text, .. } => Some((id, text)),
            _ => None,
        })
        .collect();
    assert_eq!(texts[0], (window(), Some(TITLE.text(&english()))));
    let row_text = texts[2].1.as_deref().expect("the row has text");
    assert_eq!(
        row_text,
        english().text_with_pairs(COUNT.as_str(), &[("count", "2".to_owned())])
    );
    assert_eq!(texts[1].1, None, "a node without text gets none");
}

#[test]
fn a_second_realization_of_an_equal_tree_does_not_call_the_factory() {
    let tree = tree_of(&[("a", 1), ("b", 2)]);
    let mut realizer = realizer();
    realize(&mut realizer, &tree);
    let seen = realizer.factory().calls().len();

    realize(&mut realizer, &tree_of(&[("a", 1), ("b", 2)]));

    assert!(since(&realizer, seen).is_empty());
}

#[test]
fn changing_a_switch_value_updates_the_same_peer() {
    let mut realizer = realizer();
    realize(&mut realizer, &tree_of(&[("a", 1), ("b", 1)]));
    let created = realizer.factory().calls();
    let peer_of_a = created
        .iter()
        .find_map(|call| match call {
            Call::Create { id, peer, .. } if *id == row("a") => Some(*peer),
            _ => None,
        })
        .expect("row a was created");
    let seen = created.len();

    realize(&mut realizer, &tree_of(&[("a", 2), ("b", 1)]));

    let calls = since(&realizer, seen);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(
        matches!(&calls[0], Call::Update { id, peer, .. } if *id == row("a") && *peer == peer_of_a),
        "{calls:?}"
    );
}

#[test]
fn removing_a_row_removes_one_peer_and_nothing_else() {
    let mut realizer = realizer();
    realize(&mut realizer, &tree_of(&[("a", 1), ("b", 1), ("c", 1)]));
    let seen = realizer.factory().calls().len();

    realize(&mut realizer, &tree_of(&[("a", 1), ("c", 1)]));

    let calls = since(&realizer, seen);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(
        matches!(&calls[0], Call::Remove { id, .. } if *id == row("b")),
        "{calls:?}"
    );
}

#[test]
fn a_new_row_is_created_at_its_place_without_touching_the_others() {
    let mut realizer = realizer();
    realize(&mut realizer, &tree_of(&[("a", 1), ("c", 1)]));
    let seen = realizer.factory().calls().len();

    realize(&mut realizer, &tree_of(&[("a", 1), ("b", 1), ("c", 1)]));

    let calls = since(&realizer, seen);
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(
        matches!(&calls[0], Call::Create { id, index: 1, .. } if *id == row("b")),
        "{calls:?}"
    );
    assert!(
        matches!(&calls[1], Call::Update { id, .. } if *id == row("b")),
        "{calls:?}"
    );
}

#[test]
fn reordering_rows_moves_their_peers_and_builds_none() {
    let mut realizer = realizer();
    realize(&mut realizer, &tree_of(&[("a", 1), ("b", 1), ("c", 1)]));
    let created = realizer.factory().calls();
    let peer_of_c = created
        .iter()
        .find_map(|call| match call {
            Call::Create { id, peer, .. } if *id == row("c") => Some(*peer),
            _ => None,
        })
        .expect("row c was created");
    let seen = created.len();

    realize(&mut realizer, &tree_of(&[("c", 1), ("a", 1), ("b", 1)]));

    let calls = since(&realizer, seen);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(
        matches!(&calls[0], Call::Move { id, peer, index: 0 } if *id == row("c") && *peer == peer_of_c),
        "{calls:?}"
    );
}

#[test]
fn a_language_switch_updates_the_nodes_that_have_text_and_no_other() {
    let tree = tree_of(&[("a", 1)]);
    let mut realizer = realizer();
    realize(&mut realizer, &tree);
    let seen = realizer.factory().calls().len();

    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("pt-BR"),
            Placement::Containers,
        )
        .expect("the same tree realizes in another language");

    let calls = since(&realizer, seen);
    let updated: HashSet<_> = calls
        .iter()
        .map(|call| match call {
            Call::Update { id, .. } => id.clone(),
            other => panic!("a language switch only updates, saw {other:?}"),
        })
        .collect();
    assert_eq!(updated, HashSet::from([window(), row("a")]));
}

#[test]
fn a_changed_drawn_value_updates_every_node() {
    let tree = tree_of(&[("a", 1), ("b", 1)]);
    let mut realizer = realizer();
    realize(&mut realizer, &tree);
    let seen = realizer.factory().calls().len();
    let mut drawn = DrawnValues::DEFAULT;
    drawn.card.radius += 1;

    realizer
        .realize(&tree, &drawn, &english(), Placement::Containers)
        .expect("the same tree realizes with new drawn values");

    let calls = since(&realizer, seen);
    assert_eq!(calls.len(), tree.nodes().count(), "{calls:?}");
    assert!(calls.iter().all(|call| matches!(call, Call::Update { .. })));
}

#[test]
fn container_placement_hands_each_node_the_hint_of_its_container() {
    let tree = tree_of(&[("a", 1)]);
    let mut realizer = realizer();

    realize(&mut realizer, &tree);

    let calls = realizer.factory().calls();
    let creates = calls
        .iter()
        .filter(|call| matches!(call, Call::Create { .. }));
    for (call, node) in creates.zip(tree.nodes()) {
        let Call::Create { position, .. } = call else {
            unreachable!("only creates are kept");
        };
        assert_eq!(
            *position,
            Position::Container(container_hints(node, false, &DrawnValues::DEFAULT))
        );
    }
}

#[test]
fn frame_placement_hands_each_node_its_frame() {
    let tree = tree_of(&[("a", 1)]);
    let frames: Vec<_> = tree
        .nodes()
        .zip(1..)
        .map(|(node, n)| Frame {
            id: node.id.clone(),
            rect: Rect {
                x: n,
                y: 2 * n,
                width: 3 * n,
                height: 4 * n,
            },
        })
        .collect();
    let mut realizer = realizer();

    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &english(),
            Placement::Frames(&frames),
        )
        .expect("every node has a frame");

    let calls = realizer.factory().calls();
    let creates = calls
        .iter()
        .filter(|call| matches!(call, Call::Create { .. }));
    for (call, frame) in creates.zip(&frames) {
        let Call::Create { position, .. } = call else {
            unreachable!("only creates are kept");
        };
        assert_eq!(*position, Position::Frame(frame.rect));
    }
}

#[test]
fn a_node_without_a_frame_is_refused_before_the_factory_is_called() {
    let tree = tree_of(&[("a", 1)]);
    let mut frames: Vec<_> = tree
        .nodes()
        .map(|node| Frame {
            id: node.id.clone(),
            rect: Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            },
        })
        .collect();
    let missing = frames.pop().expect("the tree has nodes").id;
    let mut realizer = realizer();

    let result = realizer.realize(
        &tree,
        &DrawnValues::DEFAULT,
        &english(),
        Placement::Frames(&frames),
    );

    assert_eq!(result, Err(RealizeError::MissingFrame(missing)));
    assert!(realizer.factory().calls().is_empty());
}

#[test]
fn the_factory_gets_each_option_in_the_localizer_s_language() {
    let mut realizer = realizer();

    realize(&mut realizer, &picker(&SECTIONS, Some(1)));

    let calls = realizer.factory().calls();
    let choice = calls
        .iter()
        .filter(|call| matches!(call, Call::Create { .. }))
        .nth(1)
        .expect("the choice was created");
    let (options, selected) = options_of(choice);
    let rules = english().text("ui-tab-rules");
    let layouts = english().text("ui-tab-layouts");
    assert_ne!(rules, "ui-tab-rules", "the catalog has the id");
    assert_eq!(
        texts(options),
        [("rules", rules.as_str()), ("layouts", layouts.as_str())]
    );
    assert_eq!(selected, Some(1));
}

#[test]
fn a_language_switch_updates_a_choice_whose_only_text_is_in_its_options() {
    let tree = picker(&SECTIONS, Some(0));
    let mut realizer = realizer();
    realize(&mut realizer, &tree);
    let seen = realizer.factory().calls().len();

    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("pt-BR"),
            Placement::Containers,
        )
        .expect("the same tree realizes in another language");

    let calls = since(&realizer, seen);
    let updates: Vec<&Call> = calls
        .iter()
        .filter(|call| matches!(call, Call::Update { id, .. } if *id == window().child("picker")))
        .collect();
    assert_eq!(updates.len(), 1, "{calls:?}");
    let (options, selected) = options_of(updates[0]);
    let portuguese = Localizer::with_locale("pt-BR");
    let (rules, layouts) = (
        portuguese.text("ui-tab-rules"),
        portuguese.text("ui-tab-layouts"),
    );
    assert_ne!(
        rules,
        english().text("ui-tab-rules"),
        "the language changed"
    );
    assert_eq!(
        texts(options),
        [("rules", rules.as_str()), ("layouts", layouts.as_str())]
    );
    assert_eq!(selected, Some(0));
}

#[test]
fn a_peer_gets_the_enabled_flag_and_the_value_of_its_node() {
    let page = window().child("page");
    let page_node = TreeNode::new(page.clone(), NodeKind::Page).with_children([
        TreeNode::new(page.child("plain"), NodeKind::Switch),
        TreeNode::new(page.child("on"), NodeKind::Switch)
            .with_enabled(false)
            .with_state(NodeState::Checked(true)),
        TreeNode::new(page.child("size"), NodeKind::Number).with_state(SIZE),
        TreeNode::new(page.child("name"), NodeKind::Entry)
            .with_state(NodeState::Text("Terminal".into())),
    ]);
    let tree = Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(page_node))
        .expect("the ids are unique and nested");
    let created = Rc::new(RefCell::new(Vec::new()));
    let mut realizer = Realizer::new(Capturing {
        inner: RecordingFactory::default(),
        created: Rc::clone(&created),
    });

    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &english(),
            Placement::Containers,
        )
        .expect("a tree realizes with container placement");

    let seen: Vec<(NodeId, bool, NodeState)> = created
        .borrow()
        .iter()
        .filter(|node| node.parent.as_ref() == Some(&page))
        .map(|node| (node.id.clone(), node.enabled, node.state.clone()))
        .collect();
    assert_eq!(
        seen,
        [
            (page.child("plain"), true, NodeState::None),
            (page.child("on"), false, NodeState::Checked(true)),
            (page.child("size"), true, SIZE),
            (page.child("name"), true, NodeState::Text("Terminal".into())),
        ]
    );
}

#[test]
fn a_number_peer_receives_the_range_it_must_draw() {
    let mut realizer = Realizer::new(RecordingFactory::default());
    realize_all(&mut realizer, &number_page(None));
    let number = window()
        .child("page")
        .keyed("row", "tiling.padding")
        .child("control");
    let state = realizer
        .factory()
        .calls()
        .into_iter()
        .find_map(|call| match call {
            Call::Create { id, state, .. } if id == number => Some(state),
            _ => None,
        });
    assert_eq!(state, Some(SIZE));
}

#[test]
fn the_plain_number_box_of_a_row_keeps_its_box_width_in_a_column() {
    // A column reads a size along its own axis: a box width would become no size at all.
    let mut number = TreeNode::new(row("a"), NodeKind::Number).with_text(TextRef::new(TITLE));
    number.layout.size = SizeRule::Metric(Measure::NumberBoxWidth);
    let page = TreeNode::new(window().child("page"), NodeKind::Page).with_child(number);
    let tree = Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(page))
        .expect("the ids are unique and nested");

    let handed = handed_row(&tree);

    assert_eq!(handed.value_box_width(), Some(Measure::NumberBoxWidth));
}
