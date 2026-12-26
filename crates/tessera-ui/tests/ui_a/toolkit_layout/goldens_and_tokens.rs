// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use rstest::{fixture, rstest};
use tessera_ui::toolkit::names::Tint;

#[fixture]
fn reference_tree() -> Tree {
    preferences_tree()
}

#[test]
fn the_test_table_gives_every_name_its_own_value() {
    let table = TestTable::new();
    let every = table.every_value();

    let different: HashSet<u32> = every.iter().copied().collect();

    assert_eq!(different.len(), every.len());
}

/// The fill of a chip that is on is one value the core names and one only: the constant
/// keeps the quarter of the accent the chip fills with, and the spec of the chip reads it.
#[test]
fn the_fill_of_a_chip_that_is_on_is_one_named_value() {
    assert_eq!(spec(NodeKind::Chip).selected_fill, Some(Tint::CHIP_ON_FILL));
}

#[rstest]
#[case::light(false, Direction::Ltr, 100, GOLDEN_LIGHT)]
#[case::compact(true, Direction::Ltr, 100, GOLDEN_COMPACT)]
#[case::right_to_left(false, Direction::Rtl, 100, GOLDEN_RTL)]
#[case::text_150(false, Direction::Ltr, 150, GOLDEN_TEXT_150)]
fn the_reference_tree_resolves_to_its_golden(
    reference_tree: Tree,
    #[case] compact: bool,
    #[case] direction: Direction,
    #[case] scale_percent: u32,
    #[case] golden: &str,
) {
    let viewport = reference_viewport(compact);
    let frames = solve(
        &reference_tree,
        &TestTable::new(),
        viewport,
        direction,
        &DrawnValues::DEFAULT,
        measure_at(scale_percent),
    );
    assert_properties(&reference_tree, &frames, viewport);
    assert_eq!(outline(&frames), golden);
}

#[test]
fn every_reference_surface_keeps_the_properties_in_each_case() {
    let cases = [(false, 100), (true, 100), (false, 150), (true, 150)];
    for tree in reference_trees() {
        for (compact, scale) in cases {
            for direction in [Direction::Ltr, Direction::Rtl] {
                let viewport = reference_viewport(compact);
                let frames = solve(
                    &tree,
                    &TestTable::new(),
                    viewport,
                    direction,
                    &DrawnValues::DEFAULT,
                    measure_at(scale),
                );
                assert_properties(&tree, &frames, viewport);
            }
        }
    }
}

#[test]
fn right_to_left_is_the_exact_mirror_of_left_to_right() {
    for scale in [100, 150] {
        let ltr = reference_frames(false, Direction::Ltr, scale);
        let rtl = reference_frames(false, Direction::Rtl, scale);
        assert_eq!(ltr.len(), rtl.len());
        for (left, right) in ltr.iter().zip(&rtl) {
            assert_eq!(left.id, right.id);
            assert_eq!(left.rect.y, right.rect.y);
            assert_eq!(left.rect.width, right.rect.width);
            assert_eq!(left.rect.height, right.rect.height);
            assert_eq!(
                right.rect.x,
                reference_viewport(false).size.width - left.rect.x - left.rect.width,
                "{} is not mirrored",
                left.id
            );
        }
    }
}

#[test]
fn changing_a_name_moves_only_the_frames_that_use_it() {
    let (tree, _, b) = two_groups(Spacing::Tight);
    let measure = fixed_measure(100, 20);
    let at = |table: &TestTable| {
        solve(
            &tree,
            table,
            viewport(300, 600, false),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            &measure,
        )
    };

    let before = at(&TestTable::new());
    let after = at(&TestTable::new().with_spacing(Spacing::Tight, 40));

    assert_eq!(
        changed_ids(&before, &after),
        [b.to_string(), b.child("second").to_string()]
    );
}

#[test]
fn a_name_nothing_reads_moves_no_frame() {
    let (tree, _, _) = two_groups(Spacing::Tight);
    let measure = fixed_measure(100, 20);
    let at = |table: &TestTable| {
        solve(
            &tree,
            table,
            viewport(300, 600, false),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            &measure,
        )
    };

    let before = at(&TestTable::new());
    let after = at(&TestTable::new().with_metric(Measure::CardRadius, 99));

    assert_eq!(before, after);
}

#[test]
fn sizes_divide_the_row_by_value_fill_and_fraction() {
    let (tree, [value, rest, quarter, other]) = sizing_row();
    let table = TestTable::new();
    let frames = solve(
        &tree,
        &table,
        viewport(800, 100, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        fixed_measure(10, 10),
    );

    let value_width = table.metric(Measure::ValueWidth);
    let fill = (800 - value_width - 200) / 2;
    let column = |x, width| Rect {
        x,
        y: 0,
        width,
        height: 100,
    };
    assert_eq!(*frame_of(&frames, &value), column(0, value_width));
    assert_eq!(*frame_of(&frames, &rest), column(value_width, fill));
    assert_eq!(
        *frame_of(&frames, &quarter),
        column(value_width + fill, 200)
    );
    assert_eq!(
        *frame_of(&frames, &other),
        column(value_width + fill + 200, fill)
    );
}

#[test]
fn a_row_wider_than_the_viewport_is_cut_at_its_edge() {
    let (tree, [value, rest, quarter, _]) = sizing_row();
    let table = TestTable::new();
    let width = table.metric(Measure::ValueWidth) + 5;
    let viewport = viewport(width, 100, false);
    let frames = solve(
        &tree,
        &table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        fixed_measure(10, 10),
    );

    assert_properties(&tree, &frames, viewport);
    assert_eq!(
        frame_of(&frames, &value).width,
        table.metric(Measure::ValueWidth)
    );
    assert_eq!(frame_of(&frames, &rest).width, 0);
    let quarter_edge = frame_of(&frames, &quarter);
    assert_eq!(quarter_edge.x, table.metric(Measure::ValueWidth));
    assert_eq!(quarter_edge.width, 5);
}

#[test]
fn a_control_size_name_gives_the_extent_along_the_flow() {
    let window = surface_root();
    let root = TreeNode::new(window.clone(), NodeKind::Window)
        .with_layout(LayoutSpec {
            gap: None,
            ..spec(NodeKind::Window)
        })
        .with_child(leaf(
            &window,
            "button",
            LayoutSpec {
                size: SizeRule::Control(ControlSize::Compact),
                ..spec(NodeKind::Button)
            },
        ));
    let table = TestTable::new();
    let frames = solve(
        &Tree::new(root).expect("ids nest"),
        &table,
        viewport(300, 300, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        fixed_measure(10, 10),
    );

    assert_eq!(
        frame_of(&frames, &window.child("button")).height,
        table.control_size(ControlSize::Compact)
    );
}

#[test]
fn a_text_role_is_the_least_height_of_its_node() {
    let window = surface_root();
    let root = TreeNode::new(window.clone(), NodeKind::Window).with_child(leaf(
        &window,
        "heading",
        LayoutSpec {
            text: Some(Text::Heading),
            ..spec(NodeKind::Info)
        },
    ));
    let table = TestTable::new();
    let frames = solve(
        &Tree::new(root).expect("ids nest"),
        &table,
        viewport(300, 300, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        fixed_measure(10, 0),
    );

    assert_eq!(
        frame_of(&frames, &window.child("heading")).height,
        table.text(Text::Heading)
    );
}

#[test]
fn an_overlay_floats_over_the_page_and_moves_nothing() {
    let window = surface_root();
    let page_layout = LayoutSpec {
        gap: None,
        pad: None,
        ..spec(NodeKind::Page)
    };
    let build = |with_overlay: bool| {
        let page = TreeNode::new(window.child("page"), NodeKind::Page)
            .with_layout(page_layout)
            .with_child(leaf(
                &window.child("page"),
                "button",
                spec(NodeKind::Button),
            ));
        let mut root = TreeNode::new(window.clone(), NodeKind::Window).with_child(page);
        if with_overlay {
            root = root.with_child(
                TreeNode::new(window.child("dialog"), NodeKind::Dialog).with_child(leaf(
                    &window.child("dialog"),
                    "ok",
                    spec(NodeKind::Button),
                )),
            );
        }
        Tree::new(root).expect("ids nest")
    };
    let at = |tree: &Tree| {
        solve(
            tree,
            &TestTable::new(),
            viewport(400, 400, false),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            fixed_measure(50, 20),
        )
    };

    let plain = at(&build(false));
    let floating = at(&build(true));

    assert_eq!(plain, floating[..plain.len()]);
    let dialog = frame_of(&floating, &window.child("dialog"));
    assert_eq!(
        dialog.x * 2 + dialog.width,
        400,
        "the dialog is centred across"
    );
    assert_eq!(
        dialog.y * 2 + dialog.height,
        400,
        "the dialog is centred down"
    );
}

#[test]
fn the_compact_form_drops_the_sidebar_and_insets_the_page() {
    let tree = preferences_tree();
    let table = TestTable::new();
    let sidebar = surface_root().child("sidebar");
    let group = surface_root()
        .keyed("page", "arrangement")
        .keyed("group", "scope");
    let at = |compact| {
        solve(
            &tree,
            &table,
            reference_viewport(compact),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            measure_at(100),
        )
    };

    let wide = at(false);
    let narrow = at(true);

    assert!(wide.iter().any(|frame| frame.id == sidebar));
    assert!(
        narrow
            .iter()
            .all(|frame| !frame.id.to_string().contains("sidebar"))
    );
    assert_eq!(
        frame_of(&narrow, &group).x,
        table.metric(Measure::CompactInset)
    );
    assert_eq!(
        frame_of(&wide, &group).x,
        table.metric(Measure::SidebarWidth) + table.spacing(Spacing::Page)
    );
}

#[test]
fn the_compact_form_stacks_the_row_controls() {
    let list = surface_root()
        .keyed("page", "arrangement")
        .keyed("list", "shortcuts");
    let row = list.keyed("row", "toggle-tiling");
    let recorder = row.child("recorder");
    let tree = preferences_tree();
    let at = |compact| {
        solve(
            &tree,
            &TestTable::new(),
            reference_viewport(compact),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            measure_at(100),
        )
    };

    let wide = at(false);
    let narrow = at(true);
    let (wide_recorder, narrow_recorder) =
        (frame_of(&wide, &recorder), frame_of(&narrow, &recorder));

    assert_eq!(
        wide_recorder.width,
        measure_at(100)(
            &TreeNode::new(recorder.clone(), NodeKind::ShortcutRecorder),
            u32::MAX
        )
        .width
    );
    // The recorder fills the row inside its side pads.
    let (pad, narrow_row) = (
        DrawnValues::list_row().padding.inline,
        frame_of(&narrow, &row),
    );
    assert_eq!(narrow_recorder.width, narrow_row.width - 2 * pad);
    assert_eq!(narrow_recorder.x, narrow_row.x + pad);
}

#[test]
fn a_compact_only_node_has_a_frame_only_in_the_compact_form() {
    let window = surface_root();
    let selector = window.child("selector");
    let tree = Tree::new(TreeNode::new(window, NodeKind::Window).with_child(
        TreeNode::new(selector.clone(), NodeKind::Choice).with_layout(LayoutSpec {
            compact: Compact::Only,
            ..spec(NodeKind::Choice)
        }),
    ))
    .expect("the ids are unique and nested");
    let frames_at = |width| {
        let spec = WindowSpec::PREFERENCES;
        solve(
            &tree,
            &TestTable::new(),
            spec.viewport(size(width, spec.height())),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            fixed_measure(80, 20),
        )
    };
    let has_frame = |frames: &[Frame]| frames.iter().any(|frame| frame.id == selector);

    let compact_width = WindowSpec::PREFERENCES.compact_width();
    assert!(!has_frame(&frames_at(compact_width + 1)));
    assert!(has_frame(&frames_at(compact_width)));
}

#[test]
fn the_compact_form_starts_at_the_compact_width() {
    let spec = WindowSpec::PREFERENCES;

    assert!(
        spec.viewport(size(spec.compact_width(), spec.height()))
            .compact
    );
    assert!(
        !spec
            .viewport(size(spec.compact_width() + 1, spec.height()))
            .compact
    );
}

#[test]
fn a_node_is_shown_unless_the_form_it_is_in_hides_it() {
    let shown_in = |compact: Compact, form: bool| {
        let node = TreeNode::new(surface_root(), NodeKind::Group).with_layout(LayoutSpec {
            compact,
            ..spec(NodeKind::Group)
        });
        shown(&node, form)
    };

    for (compact, wide, narrow) in [
        (Compact::Keep, true, true),
        (Compact::Stack, true, true),
        (Compact::Inset, true, true),
        (Compact::Hide, true, false),
        (Compact::Only, false, true),
    ] {
        assert_eq!(shown_in(compact, false), wide, "{compact:?} wide");
        assert_eq!(shown_in(compact, true), narrow, "{compact:?} compact");
    }
}
