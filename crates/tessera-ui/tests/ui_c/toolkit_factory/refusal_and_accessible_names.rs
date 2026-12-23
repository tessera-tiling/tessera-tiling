// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_refusal_node_is_created_and_removed_with_the_tree() {
    let mut realizer = Realizer::new(RecordingFactory::default());
    realize_all(&mut realizer, &number_page(None));
    let error = window()
        .child("page")
        .keyed("row", "tiling.padding")
        .child("error");

    let before = realizer.factory().calls().len();
    realize_all(
        &mut realizer,
        &number_page(Some(tessera_i18n::ids::ERROR_UI_PREFERENCE_NUMBER)),
    );
    let added = realizer.factory().calls().split_off(before);
    assert!(
        matches!(added.as_slice(), [Call::Create { id, text: Some(text), .. }, Call::Update { id: updated, .. }]
            if *id == error && *updated == error && !text.is_empty()),
        "{added:?}"
    );

    let before = realizer.factory().calls().len();
    realize_all(&mut realizer, &number_page(None));
    let removed = realizer.factory().calls().split_off(before);
    assert!(
        matches!(removed.as_slice(), [Call::Remove { id, .. }] if *id == error),
        "{removed:?}"
    );
    assert_eq!(
        number_page(Some(tessera_i18n::ids::ERROR_UI_PREFERENCE_NUMBER))
            .get(&error)
            .map(|node| node.level),
        Some(Level::Failure)
    );
}

#[test]
fn a_refreshed_peer_shows_the_value_of_the_tree_again() {
    let mut realizer = Realizer::new(RecordingFactory::default());
    realize_all(&mut realizer, &number_page(None));
    let number = window()
        .child("page")
        .keyed("row", "tiling.padding")
        .child("control");
    let before = realizer.factory().calls().len();
    realizer.refresh(&number);
    realizer.refresh(&window().child("absent"));
    let calls = realizer.factory().calls().split_off(before);
    assert!(
        matches!(calls.as_slice(), [Call::Update { id, state, .. }] if *id == number && *state == SIZE),
        "{calls:?}"
    );
}

#[test]
fn the_accessible_name_is_resolved_like_the_text_and_leaves_the_text_alone() {
    let created = Rc::new(RefCell::new(Vec::new()));
    let mut realizer = Realizer::new(Capturing {
        inner: RecordingFactory::default(),
        created: Rc::clone(&created),
    });

    realizer
        .realize(
            &labelled_tree(2),
            &DrawnValues::DEFAULT,
            &english(),
            Placement::Containers,
        )
        .expect("a tree realizes with container placement");

    let created = created.borrow();
    let labelled = created
        .iter()
        .find(|node| node.id == row("a"))
        .expect("the row was created");
    let expected_name = tessera_ui::toolkit::component::TextRef::new(WINDOW_LABEL)
        .arg(
            "app",
            tessera_ui::toolkit::component::TextArg::Data("Alacritty".into()),
        )
        .arg(
            "title",
            tessera_ui::toolkit::component::TextArg::Data("Notes".into()),
        )
        .arg("area", tessera_ui::toolkit::component::TextArg::Count(2))
        .resolve(&english());
    assert_eq!(
        labelled.accessible_name.as_deref(),
        Some(expected_name.as_str())
    );
    assert_eq!(labelled.text, Some(TITLE.text(&english())));
    let page = created
        .iter()
        .find(|node| node.id == window().child("page"))
        .expect("the page was created");
    assert_eq!(page.accessible_name, None, "a node without one gets none");
}

#[test]
fn a_node_built_with_of_equals_the_one_the_realizer_hands_the_factory() {
    let labelled = TreeNode::new(row("a"), NodeKind::Switch)
        .with_text(TextRef::new(TITLE))
        .with_accessible_name(TextRef::new(COUNT).arg("count", TextArg::Count(3)));
    let page = TreeNode::new(window().child("page"), NodeKind::Page).with_child(labelled.clone());
    let tree = Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(page))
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

    let created = created.borrow();
    let handed = created
        .iter()
        .find(|node| node.id == row("a"))
        .expect("the row was created");
    let built = ResolvedNode::of(
        &labelled,
        handed.parent.clone(),
        handed.index,
        handed.position,
        &english(),
        Rc::clone(&handed.drawn),
    );
    assert_eq!(&built, handed);
    assert_eq!(
        (built.parent, built.index),
        (handed.parent.clone(), handed.index)
    );
}

#[test]
fn changing_only_the_accessible_name_updates_the_same_peer() {
    let mut realizer = realizer();
    realize(&mut realizer, &labelled_tree(1));
    let created = realizer.factory().calls();
    let peer_of_row = created
        .iter()
        .find_map(|call| match call {
            Call::Create { id, peer, .. } if *id == row("a") => Some(*peer),
            _ => None,
        })
        .expect("the row was created");
    let seen = created.len();

    realize(&mut realizer, &labelled_tree(2));

    let calls = since(&realizer, seen);
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(
        matches!(&calls[0], Call::Update { id, peer, text, .. }
            if *id == row("a") && *peer == peer_of_row && *text == Some(TITLE.text(&english()))),
        "{calls:?}"
    );
}

#[test]
fn the_accelerator_of_a_node_reaches_its_resolved_node() {
    let created = Rc::new(RefCell::new(Vec::new()));
    let mut realizer = Realizer::new(Capturing {
        inner: RecordingFactory::default(),
        created: Rc::clone(&created),
    });

    realizer
        .realize(
            &hinted_tree(Some("<Control><Alt>t")),
            &DrawnValues::DEFAULT,
            &english(),
            Placement::Containers,
        )
        .expect("a tree realizes with container placement");

    let created = created.borrow();
    let find = |id: NodeId| created.iter().find(|node| node.id == id).expect("created");
    assert_eq!(
        find(row("a")).accelerator,
        TrayShortcut::parse("<Control><Alt>t")
    );
    assert_eq!(
        find(window().child("page")).accelerator,
        None,
        "a node without one gets none"
    );
}

#[test]
fn changing_only_the_accelerator_updates_the_same_peer() {
    let mut realizer = realizer();
    realize(&mut realizer, &hinted_tree(Some("<Control><Alt>t")));
    let seen = realizer.factory().calls().len();

    realize(&mut realizer, &hinted_tree(Some("<Control><Alt>r")));

    let calls = since(&realizer, seen);
    assert!(
        matches!(calls.as_slice(), [Call::Update { id, .. }] if *id == row("a")),
        "{calls:?}"
    );
}

#[test]
fn the_control_size_reaches_its_resolved_node() {
    let compact = shaped_tree(|node| TreeNode {
        control_size: ControlSize::Compact,
        ..node
    });
    assert_eq!(handed_row(&compact).control_size, ControlSize::Compact);
    assert_eq!(
        handed_row(&shaped_tree(|node| node)).control_size,
        ControlSize::Regular
    );
    assert_change_updates_the_row(&shaped_tree(|node| node), &compact);
}

#[test]
fn the_symbol_reaches_its_resolved_node() {
    let with = shaped_tree(|node| node.with_symbol(Symbol::Copy));
    assert_eq!(handed_row(&with).symbol, Some(Symbol::Copy));
    assert_eq!(handed_row(&shaped_tree(|node| node)).symbol, None);
    assert_change_updates_the_row(&shaped_tree(|node| node), &with);
}

#[test]
fn the_section_a_node_opens_reaches_its_resolved_node() {
    let opens = |section| shaped_tree(move |node| node.with_opens(section));
    assert_eq!(
        handed_row(&opens(SectionId::Rules)).opens,
        Some(SectionId::Rules)
    );
    assert_eq!(handed_row(&shaped_tree(|node| node)).opens, None);
    assert_change_updates_the_row(&opens(SectionId::Rules), &opens(SectionId::Mouse));
}

#[test]
fn the_diagram_reaches_its_resolved_node() {
    let diagram = |kind: RowDiagram| shaped_tree(move |node| node.with_diagram(kind.geometry()));
    assert_eq!(
        handed_row(&diagram(RowDiagram::SwapOnDrag)).diagram,
        Some(RowDiagram::SwapOnDrag.geometry())
    );
    assert_eq!(handed_row(&shaped_tree(|node| node)).diagram, None);
    assert_change_updates_the_row(
        &diagram(RowDiagram::SwapOnDrag),
        &diagram(RowDiagram::ResizeOnDrag),
    );
}

#[test]
fn the_preview_reaches_its_resolved_node() {
    let frame = |aspect| PreviewFrame {
        layout: Some(LayoutId::Wide),
        aspect,
        cap_width: Some(120.0),
        spacing: None,
        layout_spacing: None,
        windows: None,
        options: None,
    };
    let preview = |aspect| shaped_tree(move |node| node.with_preview(frame(aspect)));
    assert_eq!(handed_row(&preview(0.5)).preview, Some(frame(0.5)));
    assert_eq!(handed_row(&shaped_tree(|node| node)).preview, None);
    assert_change_updates_the_row(&preview(0.5), &preview(0.75));
}

#[test]
fn the_attention_text_reaches_its_resolved_node_in_the_localizer_s_language() {
    let attention = |count| {
        shaped_tree(move |node| {
            node.with_attention(TextRef::new(COUNT).arg("count", TextArg::Count(count)))
        })
    };
    assert_eq!(
        handed_row(&attention(2)).attention,
        handed_row(&switch_text(2)).text
    );
    assert_eq!(handed_row(&shaped_tree(|node| node)).attention, None);
    assert_change_updates_the_row(&attention(1), &attention(2));
}

#[test]
fn the_miniature_reaches_its_resolved_node() {
    let miniature = |hidden| Miniature {
        layout: LayoutId::Wide,
        tiled: Vec::new(),
        floating: Vec::new(),
        hidden,
        picture_aspect: None,
    };
    let drawn = |hidden| shaped_tree(move |node| node.with_miniature(miniature(hidden)));
    assert_eq!(handed_row(&drawn(1)).miniature, Some(miniature(1)));
    assert_eq!(handed_row(&shaped_tree(|node| node)).miniature, None);
    assert_change_updates_the_row(&drawn(1), &drawn(2));
}

#[test]
fn a_monitor_topology_change_updates_the_resolved_row() {
    let topology = |width| MonitorTopology {
        monitors: vec![MonitorRect {
            id: 1,
            name: "Monitor".into(),
            connector: None,
            x: 0,
            y: 0,
            width,
            height: 1080,
            active: true,
            focused: true,
        }],
    };
    let tree = |width| shaped_tree(move |node| node.with_monitor_topology(topology(width)));

    let before = tree(1920);
    let after = tree(2560);
    let resolved_before = handed_row(&before);
    let resolved_after = handed_row(&after);
    assert_eq!(resolved_before.monitor_topology, Some(topology(1920)));
    assert_ne!(resolved_before, resolved_after);
    assert_change_updates_the_row(&before, &after);
}
