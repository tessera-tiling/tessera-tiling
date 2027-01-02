// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_container_hint_names_the_axis_the_alignment_and_the_spacing() {
    let node = TreeNode::new(surface_root(), NodeKind::ListRow);

    assert_eq!(
        container_hints(&node, false, &DrawnValues::DEFAULT),
        ContainerHint {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Row),
            drawn_gap: None,
            pad: Some(Inset::Drawn {
                inline: DrawnValues::list_row().padding.inline,
                block: DrawnValues::list_row().padding.block,
                top: 0,
            }),
            min_height: None,
            wrap: false,
            max_children_per_line: None,
            line_gap: None,
            shares: true,
            columns: None,
            trail: true,
            buttons: None,
            grid: None,
            title_gap: None,
            flush: false,
            pad_name: None,
        }
    );
}

#[test]
fn the_compact_container_hint_stacks_a_row_and_insets_a_page() {
    let row = container_hints(
        &TreeNode::new(surface_root(), NodeKind::ListRow),
        true,
        &DrawnValues::DEFAULT,
    );
    let page = TreeNode::new(surface_root(), NodeKind::Page);

    assert_eq!(
        (row.axis, row.align, row.shares),
        (Axis::Vertical, Align::Stretch, false)
    );
    assert_eq!(
        container_hints(&page, false, &DrawnValues::DEFAULT).pad,
        Some(Inset::Space(Spacing::Page))
    );
    assert_eq!(
        container_hints(&page, true, &DrawnValues::DEFAULT).pad,
        Some(Inset::Metric(Measure::CompactInset))
    );
}

#[test]
fn a_search_field_holding_only_its_popup_has_the_measured_height() {
    let window = surface_root();
    let search = window.child("search");
    let root = TreeNode::new(window.clone(), NodeKind::Window).with_child(
        TreeNode::new(search.clone(), NodeKind::Search)
            .with_layout(spec(NodeKind::Search))
            .with_child(
                TreeNode::new(search.child("popup"), NodeKind::SearchPopup)
                    .with_layout(spec(NodeKind::SearchPopup)),
            ),
    );
    let frames = solve(
        &Tree::new(root).expect("ids nest"),
        &TestTable::new(),
        viewport(300, 300, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        fixed_measure(50, 20),
    );

    assert_eq!(frame_of(&frames, &search).height, 20);
}

#[test]
fn a_long_label_wraps_in_its_row_and_the_control_keeps_its_width() {
    let window = surface_root();
    let row = window.child("row");
    let root = TreeNode::new(window.clone(), NodeKind::Window).with_child(
        TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_layout(spec(NodeKind::ListRow))
            .with_children([
                TreeNode::new(row.child("label"), NodeKind::Info).with_layout(spec(NodeKind::Info)),
                TreeNode::new(row.child("control"), NodeKind::Switch)
                    .with_layout(spec(NodeKind::Switch)),
            ]),
    );
    let measure = |node: &TreeNode, limit: u32| {
        let (width, height) = if node.kind == NodeKind::Info {
            (500, 20)
        } else {
            (44, 24)
        };
        if width > limit {
            size(limit, height * width.div_ceil(limit))
        } else {
            size(width, height)
        }
    };
    let frames = solve(
        &Tree::new(root).expect("ids nest"),
        &TestTable::new(),
        viewport(300 + row_pad_inline(), 300, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure,
    );

    let (label, control) = (
        frame_of(&frames, &row.child("label")),
        frame_of(&frames, &row.child("control")),
    );
    assert_eq!(control.width, 44);
    assert_eq!(label.width, 300 - 44 - table_gap());
    assert_eq!(label.height, 60);
    assert_eq!(control.x, label.x + label.width + table_gap());
}

#[test]
fn a_chip_whose_label_wraps_is_as_tall_as_its_lines() {
    let window = surface_root();
    let row = window.child("row");
    let chip = row.child("chip");
    let root = TreeNode::new(window.clone(), NodeKind::Window).with_child(
        TreeNode::new(row.clone(), NodeKind::Group)
            .with_layout(spec(NodeKind::Group))
            .with_child(
                TreeNode::new(chip.clone(), NodeKind::Chip).with_layout(spec(NodeKind::Chip)),
            ),
    );
    let height_at = |width: u32| {
        let frames = solve(
            &Tree::new(root.clone()).expect("ids nest"),
            &TestTable::new(),
            viewport(width, 300, false),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |_: &TreeNode, limit: u32| {
                // A label of 100 points a line, wrapped by word at the width it is given.
                size(100.min(limit), 20 * 100u32.div_ceil(limit.max(1)))
            },
        );
        frame_of(&frames, &chip).height
    };

    assert_eq!(height_at(300), 20);
    assert_eq!(height_at(50), 40);
}

#[test]
fn two_long_text_children_share_an_overflowing_row_and_both_wrap() {
    let window = surface_root();
    let row = window.child("row");
    let root = TreeNode::new(window.clone(), NodeKind::Window).with_child(
        TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_layout(spec(NodeKind::ListRow))
            .with_children([
                TreeNode::new(row.child("label"), NodeKind::Info).with_layout(spec(NodeKind::Info)),
                TreeNode::new(row.child("value"), NodeKind::Info).with_layout(spec(NodeKind::Info)),
            ]),
    );
    let measure = |_: &TreeNode, limit: u32| {
        if limit < 500 {
            size(limit, 20 * 500u32.div_ceil(limit.max(1)))
        } else {
            size(500, 20)
        }
    };
    let frames = solve(
        &Tree::new(root).expect("ids nest"),
        &TestTable::new(),
        viewport(300 + row_pad_inline(), 300, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure,
    );

    let (label, value) = (
        frame_of(&frames, &row.child("label")),
        frame_of(&frames, &row.child("value")),
    );
    assert!(label.width > 0 && value.width > 0);
    assert!(label.height > 20 && value.height > 20);
    assert!(label.width + table_gap() + value.width <= 300);
    assert_eq!(value.x, label.x + label.width + table_gap());
}

#[test]
fn a_long_label_leaves_a_wide_non_wrapping_control_its_width() {
    let row = surface_root().child("row");
    let entry =
        TreeNode::new(row.child("second"), NodeKind::Entry).with_layout(spec(NodeKind::Entry));
    let (frames, second) = label_row(entry, &row);

    let (label, entry) = (
        frame_of(&frames, &row.child("label")),
        frame_of(&frames, &second),
    );
    assert_eq!(entry.width, 200);
    assert_eq!(label.width, 300 - 200 - table_gap());
    assert!(label.height > 20);
    assert!(label.width + table_gap() + entry.width <= 300);
}

#[test]
fn a_long_label_next_to_a_fixed_sibling_keeps_the_row_inside_its_width() {
    let row = surface_root().child("row");
    let fixed = leaf(
        &row,
        "second",
        LayoutSpec {
            size: SizeRule::Metric(Measure::SidebarWidth),
            ..spec(NodeKind::Button)
        },
    );
    let (frames, second) = label_row(fixed, &row);

    let (label, fixed) = (
        frame_of(&frames, &row.child("label")),
        frame_of(&frames, &second),
    );
    assert_eq!(fixed.width, 200);
    assert_eq!(label.width, 300 - 200 - table_gap());
    assert!(label.height > 20);
    assert!(label.width + table_gap() + fixed.width <= 300);
}

#[test]
fn an_entry_and_a_button_wider_than_the_row_stay_inside_it() {
    let row = surface_root().child("row");
    let window = surface_root();
    let root = TreeNode::new(window, NodeKind::Window).with_child(
        TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_layout(spec(NodeKind::ListRow))
            .with_children([
                TreeNode::new(row.child("entry"), NodeKind::Entry)
                    .with_layout(spec(NodeKind::Entry)),
                TreeNode::new(row.child("button"), NodeKind::Button)
                    .with_layout(spec(NodeKind::Button)),
            ]),
    );
    let measure = |node: &TreeNode, limit: u32| {
        let width = if node.kind == NodeKind::Entry {
            250
        } else {
            120
        };
        size(width.min(limit), 24)
    };
    let frames = solve(
        &Tree::new(root).expect("ids nest"),
        &TestTable::new(),
        viewport(300 + row_pad_inline(), 300, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure,
    );

    let (entry, button) = (
        frame_of(&frames, &row.child("entry")),
        frame_of(&frames, &row.child("button")),
    );
    assert_eq!(button.width, 120);
    assert_eq!(entry.width, 300 - 120 - table_gap());
}

#[test]
fn a_node_spanning_the_whole_cross_extent_ignores_the_alignment_of_its_row() {
    let window = surface_root();
    let root = TreeNode::new(window.clone(), NodeKind::Window)
        .with_layout(LayoutSpec {
            align: Align::Start,
            gap: None,
            ..spec(NodeKind::Window)
        })
        .with_children([
            leaf(&window, "own", spec(NodeKind::Button)),
            leaf(
                &window,
                "full",
                LayoutSpec {
                    span: Span::Full,
                    ..spec(NodeKind::Button)
                },
            ),
        ]);
    let frames = solve(
        &Tree::new(root).expect("ids nest"),
        &TestTable::new(),
        viewport(300, 300, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        fixed_measure(50, 20),
    );

    assert_eq!(frame_of(&frames, &window.child("own")).width, 50);
    assert_eq!(frame_of(&frames, &window.child("full")).width, 300);
}

#[test]
fn a_compact_rule_hides_a_node_only_in_the_compact_form() {
    let window = surface_root();
    let root = TreeNode::new(window.clone(), NodeKind::Window).with_child(leaf(
        &window,
        "aside",
        LayoutSpec {
            compact: Compact::Hide,
            ..spec(NodeKind::Button)
        },
    ));
    let tree = Tree::new(root).expect("ids nest");
    let frames_at = |compact| {
        solve(
            &tree,
            &TestTable::new(),
            viewport(300, 300, compact),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            fixed_measure(50, 20),
        )
    };

    assert_eq!(frames_at(false).len(), 2);
    assert_eq!(frames_at(true).len(), 1);
}

/// A node that indents its pad in the compact form has no pad in the wide form, and in the
/// compact one only at the start edge: the end, top and bottom edges have none.
#[test]
fn an_indent_pads_only_the_start_edge_and_only_in_the_compact_form() {
    let window = surface_root();
    let group = window.child("group");
    let layout = LayoutSpec {
        axis: Axis::Horizontal,
        align: Align::Start,
        pad: Some(Spacing::CompactIndent),
        compact: Compact::Indent,
        ..spec(NodeKind::Group)
    };
    let node = TreeNode::new(group.clone(), NodeKind::Group)
        .with_layout(layout)
        .with_child(leaf(&group, "button", spec(NodeKind::Button)));
    assert_eq!(
        container_hints(&node, false, &DrawnValues::DEFAULT).pad,
        None
    );
    assert_eq!(
        container_hints(&node, true, &DrawnValues::DEFAULT).pad,
        Some(Inset::Start(Spacing::CompactIndent))
    );

    let tree =
        Tree::new(TreeNode::new(window, NodeKind::Window).with_child(node)).expect("ids nest");
    let indent = TestTable::new().spacing(Spacing::CompactIndent);
    let at = |compact, direction| {
        let frames = solve(
            &tree,
            &TestTable::new(),
            viewport(300, 300, compact),
            direction,
            &DrawnValues::DEFAULT,
            fixed_measure(50, 20),
        );
        let outer = *frame_of(&frames, &group);
        let inner = *frame_of(&frames, &group.child("button"));
        (outer, inner)
    };

    let (outer, inner) = at(false, Direction::Ltr);
    assert_eq!((inner.x, inner.y), (outer.x, outer.y));
    assert_eq!(outer.height, inner.height);

    let (outer, inner) = at(true, Direction::Ltr);
    assert_eq!((inner.x, inner.y), (outer.x + indent, outer.y));
    assert_eq!(outer.height, inner.height);

    let (outer, inner) = at(true, Direction::Rtl);
    assert_eq!(inner.x + inner.width + indent, outer.x + outer.width);
    assert_eq!(inner.y, outer.y);
}

#[test]
fn a_realizer_places_the_containers_in_the_compact_form_once_it_is_set() {
    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::Position;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui_test_support::test_support::{Call, RecordingFactory};

    let window = surface_root();
    let row = window.child("row");
    let node = |name: &'static str, compact: Compact| {
        leaf(
            &row,
            name,
            LayoutSpec {
                compact,
                ..spec(NodeKind::Button)
            },
        )
    };
    let tree = Tree::new(TreeNode::new(window, NodeKind::Window).with_child(
        TreeNode::new(row.clone(), NodeKind::ListRow).with_children([
            node("both", Compact::Keep),
            node("wide", Compact::Hide),
            node("narrow", Compact::Only),
        ]),
    ))
    .expect("ids nest");
    let realize = |realizer: &mut Realizer<RecordingFactory>| {
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("the tree realizes");
    };
    let calls = |realizer: &Realizer<RecordingFactory>| -> Vec<(NodeId, Option<Position>)> {
        realizer
            .factory()
            .calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Create { id, position, .. } => Some((id, Some(position))),
                Call::Remove { id, .. } => Some((id, None)),
                Call::Update { .. } | Call::Move { .. } => None,
            })
            .collect()
    };
    let hinted = |id: &NodeId, compact: bool| {
        Some(Position::Container(container_hints(
            tree.get(id).expect("the node is declared"),
            compact,
            &DrawnValues::DEFAULT,
        )))
    };

    let mut realizer = Realizer::new(RecordingFactory::default());
    realize(&mut realizer);
    assert_eq!(calls(&realizer)[1], (row.clone(), hinted(&row, false)));
    let before = calls(&realizer).len();

    realizer.set_compact(true);
    realize(&mut realizer);
    assert_eq!(
        calls(&realizer)[before..],
        [
            (row.child("wide"), None),
            (row.child("narrow"), hinted(&row.child("narrow"), true)),
        ],
        "the compact form removes the wide-only node and creates the compact-only one"
    );

    let mut compact = Realizer::new(RecordingFactory::default());
    compact.set_compact(true);
    realize(&mut compact);
    assert_eq!(
        container_hints(
            tree.get(&row).expect("declared"),
            true,
            &DrawnValues::DEFAULT
        )
        .axis,
        Axis::Vertical
    );
    assert_eq!(
        calls(&compact)[1],
        (row.clone(), hinted(&row, true)),
        "the row stacks its controls"
    );
}

/// A table whose columns do not fit takes the compact form alone: after
/// [`Realizer::set_compact_under`] the nodes under the table are placed in the compact form,
/// and a row outside it keeps the wide form.
#[test]
fn a_realizer_places_one_subtree_in_the_compact_form() {
    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::Position;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui_test_support::test_support::{Call, RecordingFactory};

    let window = surface_root();
    let table = window.child("table");
    let inside = table.child("row");
    let outside = window.child("row");
    let row = |id: &NodeId| {
        let node = |name: &'static str, compact: Compact| {
            leaf(
                id,
                name,
                LayoutSpec {
                    compact,
                    ..spec(NodeKind::Button)
                },
            )
        };
        TreeNode::new(id.clone(), NodeKind::ListRow).with_children([
            node("both", Compact::Keep),
            node("wide", Compact::Hide),
            node("narrow", Compact::Only),
        ])
    };
    let tree = Tree::new(TreeNode::new(window, NodeKind::Window).with_children([
        TreeNode::new(table.clone(), NodeKind::Table).with_child(row(&inside)),
        row(&outside),
    ]))
    .expect("ids nest");
    let realize = |realizer: &mut Realizer<RecordingFactory>| {
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("the tree realizes");
    };
    let calls = |realizer: &Realizer<RecordingFactory>| -> Vec<(NodeId, Option<Position>)> {
        realizer
            .factory()
            .calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Create { id, position, .. } => Some((id, Some(position))),
                Call::Remove { id, .. } => Some((id, None)),
                Call::Update { .. } | Call::Move { .. } => None,
            })
            .collect()
    };
    let hinted = |id: &NodeId, compact: bool| {
        Some(Position::Container(container_hints(
            tree.get(id).expect("the node is declared"),
            compact,
            &DrawnValues::DEFAULT,
        )))
    };

    let mut realizer = Realizer::new(RecordingFactory::default());
    realize(&mut realizer);
    let before = calls(&realizer).len();
    realizer.set_compact_under(vec![table.clone()]);
    realize(&mut realizer);
    assert_eq!(
        calls(&realizer)[before..],
        [
            (inside.child("wide"), None),
            (
                inside.child("narrow"),
                hinted(&inside.child("narrow"), true)
            ),
        ],
        "only the table changes its form"
    );

    let mut folded = Realizer::new(RecordingFactory::default());
    folded.set_compact_under(vec![table]);
    realize(&mut folded);
    let created = calls(&folded);
    assert!(
        created.contains(&(inside.clone(), hinted(&inside, true))),
        "the row in the table stacks"
    );
    assert!(
        created.contains(&(outside.clone(), hinted(&outside, false))),
        "the row outside stays wide"
    );
    assert!(created.iter().all(|(id, _)| *id != outside.child("narrow")));

    folded.set_compact_under(Vec::new());
    let before = calls(&folded).len();
    realize(&mut folded);
    assert_eq!(
        calls(&folded)[before..],
        [
            (inside.child("narrow"), None),
            (inside.child("wide"), hinted(&inside.child("wide"), false)),
        ],
        "the table takes the wide form again"
    );
}

/// A library that places with containers asks the core which tables take the compact form at
/// the width of its page, with the sizes it measures natively: three cells 100 wide do not fit
/// 300, and fit 600. The answer changes only when the form of a table does.
#[test]
fn a_realizer_folds_the_tables_whose_cells_do_not_fit_the_width_it_is_given() {
    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui_test_support::test_support::{Call, RecordingFactory};

    let window = surface_root();
    let table = window.child("table");
    let row = table.child("row");
    let mut head = TreeNode::new(table.child("head"), NodeKind::ListRow);
    head.layout.compact = Compact::Hide;
    let mut cells = TreeNode::new(row.clone(), NodeKind::ListRow);
    cells.layout.columns = Some(tessera_ui::toolkit::layout::Columns {
        least: 10,
        title: 10,
        part: 10,
    });
    let cells = cells.with_children((0..3).map(|at| {
        let cell = row.keyed("cell", at.to_string());
        let mut name = TreeNode::new(cell.child("name"), NodeKind::Info);
        name.layout.compact = Compact::Only;
        TreeNode::new(cell.clone(), NodeKind::Group)
            .with_children([name, TreeNode::new(cell.child("pick"), NodeKind::Choice)])
    }));
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window)
            .with_child(TreeNode::new(table.clone(), NodeKind::Table).with_children([head, cells])),
    )
    .expect("ids nest");
    let measure = |_: &TreeNode, limit: u32| Size {
        width: 100.min(limit),
        height: 20,
    };
    let mut realizer = Realizer::new(RecordingFactory::default());
    let fold = |realizer: &mut Realizer<RecordingFactory>, width: u32| {
        realizer.fold_tables(
            &tree,
            &TestTable::new(),
            width,
            &DrawnValues::DEFAULT,
            measure,
        )
    };
    assert!(fold(&mut realizer, 300), "the cells do not fit 300");
    assert!(
        !fold(&mut realizer, 280),
        "still compact: nothing to realize again"
    );
    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("the tree realizes");
    let created: Vec<NodeId> = realizer
        .factory()
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Create { id, .. } => Some(id),
            _ => None,
        })
        .collect();
    assert!(created.contains(&row.keyed("cell", "0").child("name")));
    assert!(!created.contains(&table.child("head")));
    assert!(fold(&mut realizer, 600), "the cells fit 600");
}

/// A library measures a node natively, which is slow. A tree in which no table has a node that only
/// the compact form shows has one answer at every width, so nothing is measured for it.
#[test]
fn a_tree_whose_tables_have_one_form_is_not_measured() {
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::realize::Realizer;
    use tessera_ui_test_support::test_support::RecordingFactory;

    let window = surface_root();
    let table = window.child("table");
    let row = table.child("row");
    let mut cells = TreeNode::new(row.clone(), NodeKind::ListRow);
    cells.layout.columns = Some(tessera_ui::toolkit::layout::Columns {
        least: 10,
        title: 10,
        part: 10,
    });
    let cells = cells.with_children(
        (0..3).map(|at| TreeNode::new(row.keyed("cell", at.to_string()), NodeKind::Choice)),
    );
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window)
            .with_child(TreeNode::new(table, NodeKind::Table).with_child(cells)),
    )
    .expect("ids nest");
    let asked = std::cell::Cell::new(0);
    let mut realizer = Realizer::new(RecordingFactory::default());
    for width in [300, 600] {
        let changed = realizer.fold_tables(
            &tree,
            &TestTable::new(),
            width,
            &DrawnValues::DEFAULT,
            |_: &TreeNode, limit: u32| {
                asked.set(asked.get() + 1);
                Size {
                    width: 200.min(limit),
                    height: 20,
                }
            },
        );
        assert!(!changed, "no table takes another form at {width}");
    }
    assert_eq!(asked.get(), 0, "nodes measured");
}
