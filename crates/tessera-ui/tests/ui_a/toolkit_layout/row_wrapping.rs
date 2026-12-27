// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::toolkit::component::{HeadingLevel, Level, NodeState, NumberState, Symbol};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::layout::{
    Columns, FlowCard, FlowCards, Span, divider_space, flow_frames, placed_layout, stack_width,
    stretches_across,
};

use super::*;

/// A titled row of a number: its title, the number beside it. `wrap` declares the turn.
fn number_row(wrap: bool) -> (Tree, NodeId) {
    let row = surface_root().child("row");
    let number = TreeNode::new(row.child("control"), NodeKind::Number)
        .with_layout(spec(NodeKind::Number))
        .with_state(NodeState::Number(NumberState {
            value: 5,
            low: 0,
            high: 10,
            step: 1,
            draft: None,
        }));
    let list = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_layout(LayoutSpec {
            wrap,
            ..spec(NodeKind::ListRow)
        })
        .with_text(tessera_ui_test_support::adapters::unchecked_text("title"))
        .with_child(number);
    let root = TreeNode::new(surface_root(), NodeKind::Window).with_child(list);
    (Tree::new(root).expect("ids nest"), row)
}

/// The frames of the row in a wide window `width` wide; the number asks the knob, the gap and
/// the box.
fn solved(tree: &Tree, width: u32) -> Vec<Frame> {
    let table = TestTable::new();
    let asked = table.metric(Measure::SliderWidth)
        + table.spacing(Spacing::Related)
        + table.metric(Measure::ValueWidth);
    solve(
        tree,
        &table,
        viewport(width, 600, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| {
            if node.kind == NodeKind::Number {
                size(asked.min(limit), 28)
            } else {
                size(160.min(limit), 20)
            }
        },
    )
}

#[test]
fn a_titled_wrap_row_of_a_number_turns_at_the_width_the_core_declares() {
    let (tree, row) = number_row(true);
    let table = TestTable::new();
    let number = row.child("control");
    let least = stack_width(tree.get(&row).expect("the row"), &table)
        .expect("a titled wrap row of a number declares its width");
    // The title, knob, box, gaps and side pads.
    assert_eq!(
        least,
        table.metric(Measure::MinTextWidth)
            + 2 * table.spacing(Spacing::Related)
            + table.metric(Measure::SliderWidth)
            + table.metric(Measure::ValueWidth)
            + 2 * DrawnValues::list_row().padding.inline,
        "the parts and the side pads"
    );

    let beside = solved(&tree, least);
    let (title_line, at_least) = (frame_of(&beside, &row), frame_of(&beside, &number));
    assert_eq!(
        at_least.y + at_least.height / 2,
        title_line.y + title_line.height / 2,
        "as wide as it: one line, centred on the row"
    );
    assert!(at_least.x > title_line.x, "beside the title");

    let under = solved(&tree, least - 1);
    let (row_rect, narrow) = (frame_of(&under, &row), frame_of(&under, &number));
    assert_eq!(
        narrow.x,
        row_rect.x + DrawnValues::list_row().padding.inline,
        "under its title, at the row's side pad"
    );
    assert!(narrow.y > row_rect.y, "on the next line");
    assert!(
        narrow.width
            >= table.metric(Measure::SliderWidth)
                + table.spacing(Spacing::Related)
                + table.metric(Measure::ValueWidth),
        "and it is not squeezed"
    );
}

#[test]
fn a_row_that_does_not_wrap_or_has_no_number_declares_no_width() {
    let table = TestTable::new();
    let (tree, row) = number_row(false);
    assert_eq!(stack_width(tree.get(&row).expect("the row"), &table), None);

    let plain = TreeNode::new(surface_root().child("plain"), NodeKind::ListRow)
        .with_layout(LayoutSpec {
            wrap: true,
            ..spec(NodeKind::ListRow)
        })
        .with_text(tessera_ui_test_support::adapters::unchecked_text("title"));
    assert_eq!(stack_width(&plain, &table), None);
}

#[test]
fn the_compact_form_stacks_the_row_whatever_the_width() {
    let (tree, row) = number_row(true);
    let frames = solve(
        &tree,
        &TestTable::new(),
        viewport(1000, 600, true),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| size(160.min(limit), 20),
    );
    let (list, number) = (
        frame_of(&frames, &row),
        frame_of(&frames, &row.child("control")),
    );
    assert!(number.y > list.y);
}

/// A titled row stacked in a card, its control a column of two radios that fills the row.
#[test]
fn a_column_that_fills_a_stacked_row_measures_its_radios_and_the_card_holds_them() {
    let card = surface_root().child("card");
    let row = card.child("row");
    let column = row.child("control");
    let radio = |name| {
        TreeNode::new(column.child(name), NodeKind::Radio)
            .with_layout(spec(NodeKind::Radio))
            .with_text(tessera_ui_test_support::adapters::unchecked_text(name))
    };
    let root = TreeNode::new(surface_root(), NodeKind::Window).with_child(
        TreeNode::new(card.clone(), NodeKind::Card)
            .with_layout(spec(NodeKind::Card))
            .with_child(
                TreeNode::new(row.clone(), NodeKind::ListRow)
                    .with_layout(LayoutSpec {
                        axis: Axis::Vertical,
                        align: Align::Stretch,
                        ..spec(NodeKind::ListRow)
                    })
                    .with_text(tessera_ui_test_support::adapters::unchecked_text("title"))
                    .with_child(
                        TreeNode::new(column.clone(), NodeKind::Group)
                            .with_layout(LayoutSpec {
                                size: SizeRule::Fill,
                                ..spec(NodeKind::Group)
                            })
                            .with_children([radio("first"), radio("second")]),
                    ),
            ),
    );
    let frames = solve(
        &Tree::new(root).expect("ids nest"),
        &TestTable::new(),
        viewport(1000, 3000, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure_at(100),
    );
    let bottom = |id: &NodeId| {
        let rect = frame_of(&frames, id);
        rect.y + rect.height
    };
    let placed = frame_of(&frames, &column);
    assert!(placed.height > 0, "the column measures its radios");
    assert_eq!(bottom(&column), bottom(&column.child("second")));
    assert!(bottom(&row) >= bottom(&column), "the row holds the column");
    assert!(
        bottom(&card) > bottom(&row),
        "the card holds the row and its padding"
    );
}

/// A box of a named width in a row that stacks and stretches its parts keeps that width: the
/// title and the help take the width of the row, the box does not.
#[test]
fn a_box_of_a_named_width_keeps_it_in_a_stretching_stacked_row() {
    let row = surface_root().child("row");
    let entry = row.child("control");
    let root = TreeNode::new(surface_root(), NodeKind::Window).with_child(
        TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_layout(LayoutSpec {
                axis: Axis::Vertical,
                align: Align::Stretch,
                ..spec(NodeKind::ListRow)
            })
            .with_text(tessera_ui_test_support::adapters::unchecked_text("title"))
            .with_child(
                TreeNode::new(entry.clone(), NodeKind::Entry).with_layout(LayoutSpec {
                    size: SizeRule::Metric(Measure::ValueWidth),
                    ..spec(NodeKind::Entry)
                }),
            ),
    );
    let table = TestTable::new();
    let tree = Tree::new(root).expect("ids nest");
    let frames = solve(
        &tree,
        &table,
        viewport(1000, 3000, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure_at(100),
    );
    assert_eq!(
        frame_of(&frames, &entry).width,
        table.metric(Measure::ValueWidth)
    );
    // A library places the box by its placed layout: the width it keeps is the widest it grows.
    let row = tree
        .nodes()
        .find(|node| node.id == row)
        .expect("the row is in the tree");
    assert_eq!(
        placed_layout(row, 0, false).max_width,
        Some(Measure::ValueWidth)
    );
}

/// A table of three rows that share their columns: a head with no title and two titled rows,
/// each with two parts that take [`SizeRule::Fill`], solved `width` wide.
fn table_of_columns(width: u32) -> (Vec<Frame>, [NodeId; 3], Columns) {
    let window = surface_root();
    let rows = ["head", "first", "second"].map(|name| window.child(name));
    let columns = Columns {
        least: 110,
        title: 10,
        part: 13,
    };
    let row = |id: &NodeId, title: bool| {
        let row = TreeNode::new(id.clone(), NodeKind::ListRow)
            .with_layout(LayoutSpec {
                columns: Some(columns),
                ..spec(NodeKind::ListRow)
            })
            .with_children(["a", "b"].map(|name| {
                leaf(
                    id,
                    name,
                    LayoutSpec {
                        size: SizeRule::Fill,
                        ..spec(NodeKind::Button)
                    },
                )
            }));
        if title {
            row.with_text(tessera_ui_test_support::adapters::unchecked_text("title"))
        } else {
            row
        }
    };
    let root = TreeNode::new(window, NodeKind::Window)
        .with_layout(LayoutSpec {
            gap: None,
            pad: None,
            ..spec(NodeKind::Window)
        })
        .with_children([
            row(&rows[0], false),
            row(&rows[1], true),
            row(&rows[2], true),
        ]);
    let frames = solve(
        &Tree::new(root).expect("ids nest"),
        &TestTable::new(),
        viewport(width + row_pad_inline(), 600, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        fixed_measure(40, 20),
    );
    (frames, rows, columns)
}

/// The title column takes its weighted share of the width left after gaps, never under its least
/// width. A row with no title keeps the column empty, so every row starts its parts at the same place.
#[test]
fn rows_with_columns_share_them_and_the_title_column_keeps_its_least_width() {
    let (gap, pad) = (table_gap(), row_pad_inline() / 2);
    for width in [1000, 300] {
        let (frames, rows, columns) = table_of_columns(width);
        let available = width - 2 * gap;
        let weight = columns.title + 2 * columns.part;
        let title = ((available * columns.title + weight / 2) / weight).max(columns.least);
        let part = (width - title - 2 * gap) / 2;
        for row in &rows {
            assert_eq!(
                frame_of(&frames, row).width,
                width + row_pad_inline(),
                "{row}"
            );
            let (a, b) = (
                frame_of(&frames, &row.child("a")),
                frame_of(&frames, &row.child("b")),
            );
            assert_eq!(
                (a.x, a.width),
                (pad + title + gap, part),
                "{row} at {width}"
            );
            assert_eq!(
                (b.x, b.x + b.width),
                (a.x + part + gap, pad + width),
                "{row} at {width}"
            );
        }
    }
}

/// A page holding a segmented group of three chips, then a button.
fn segmented_page() -> (Tree, NodeId) {
    let page = surface_root().child("page");
    let filters = page.child("filters");
    let chips = ["a", "b", "c"].map(|key| {
        TreeNode::new(filters.keyed("chip", key), NodeKind::Chip).with_layout(spec(NodeKind::Chip))
    });
    let group = TreeNode::new(filters.clone(), NodeKind::Group)
        .with_look(Look::Segmented)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            wrap: true,
            ..spec(NodeKind::Group)
        })
        .with_children(chips);
    let root = TreeNode::new(page.clone(), NodeKind::Page)
        .with_layout(spec(NodeKind::Page))
        .with_child(group)
        .with_child(leaf(&page, "after", spec(NodeKind::Button)));
    (Tree::new(root).expect("ids nest"), filters)
}

/// A library that realizes a segmented group as one control measures the group (E3): the
/// chips are its segments, with no frame, and what follows starts under the measured height.
/// A library that does not keeps the chips placed in a flow.
#[test]
fn a_group_the_library_realizes_as_one_control_is_measured_and_its_parts_are_not_placed() {
    let (tree, filters) = segmented_page();
    let measure = |node: &TreeNode, _| {
        if node.look == Look::Segmented {
            size(300, 24)
        } else {
            size(50, 20)
        }
    };
    let at = |table: &TestTable| {
        solve(
            &tree,
            table,
            viewport(800, 600, false),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            measure,
        )
    };
    let one = at(&TestTable::new().with_one_control(Look::Segmented));
    let group = frame_of(&one, &filters);
    assert_eq!(group.height, 24, "{}", outline(&one));
    assert!(
        one.iter().all(|frame| !frame.id.is_child_of(&filters)),
        "a segment has no frame: {}",
        outline(&one)
    );
    let after = frame_of(&one, &surface_root().child("page").child("after"));
    assert!(after.y >= group.y + 24, "{}", outline(&one));

    let flow = at(&TestTable::new());
    assert_eq!(
        flow.iter()
            .filter(|frame| frame.id.is_child_of(&filters))
            .count(),
        3,
        "{}",
        outline(&flow)
    );
}

/// A banner in a line `led` by the glyph of its level, with one line of text.
fn line_banner(led: bool) -> (Tree, NodeId, NodeId) {
    let banner = surface_root().child("banner");
    let text = banner.child("text");
    let node = TreeNode::new(banner.clone(), NodeKind::Banner)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            pad: Some(Spacing::Related),
            compact: Compact::Stack,
            ..spec(NodeKind::Banner)
        })
        .with_child(TreeNode::new(text.clone(), NodeKind::Note));
    let node = if led {
        node.with_symbol(Symbol::Level(Level::Info))
    } else {
        node
    };
    let root = TreeNode::new(surface_root(), NodeKind::Window).with_child(node);
    (Tree::new(root).expect("ids nest"), banner, text)
}

#[test]
fn a_banner_in_a_line_leaves_the_glyph_of_its_level_its_side_and_a_gap() {
    let table = TestTable::new();
    let place = |led| {
        let (tree, banner, text) = line_banner(led);
        let frames = solve(
            &tree,
            &table,
            viewport(800, 600, false),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |_, limit| size(100.min(limit), 20),
        );
        (*frame_of(&frames, &banner), *frame_of(&frames, &text))
    };
    let (plain, bare) = place(false);
    let (led_banner, led) = place(true);
    let pad = table.spacing(Spacing::Related);
    assert_eq!(bare.x, plain.x + pad);
    assert_eq!(
        led.x,
        led_banner.x + pad + table.metric(Measure::IconSide) + pad,
        "the glyph and the gap lead the text"
    );
    assert_eq!(led_banner.height, plain.height, "the glyph adds no height");
}

#[test]
fn a_banner_in_a_column_keeps_its_glyph_lead() {
    let (tree, banner, text) = line_banner(true);
    let table = TestTable::new();
    let frames = solve(
        &tree,
        &table,
        viewport(800, 600, true),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| size(100.min(limit), 20),
    );
    assert_eq!(
        frame_of(&frames, &text).x,
        frame_of(&frames, &banner).x
            + table.spacing(Spacing::Related)
            + table.metric(Measure::IconSide)
            + table.spacing(Spacing::Related)
    );
}

/// A banner or a radio with its own title and one line under it: the title is a line over it.
#[test]
fn a_banner_and_a_radio_draw_their_title_over_the_line_they_hold() {
    let table = TestTable::new();
    let body = table.text(Text::Body);
    for (kind, pad) in [
        (NodeKind::Banner, Some(Spacing::Related)),
        (NodeKind::Radio, None),
    ] {
        let id = surface_root().child("titled");
        let hint = id.child("hint");
        let node = TreeNode::new(id.clone(), kind)
            .with_layout(LayoutSpec {
                align: Align::Stretch,
                pad,
                text: None,
                ..spec(kind)
            })
            .with_text(tessera_ui_test_support::adapters::unchecked_text("title"))
            .with_child(TreeNode::new(hint.clone(), NodeKind::Note));
        let root = TreeNode::new(surface_root(), NodeKind::Window).with_child(node);
        let tree = Tree::new(root).expect("ids nest");
        let frames = solve(
            &tree,
            &table,
            viewport(800, 600, false),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |_, limit| size(100.min(limit), 20),
        );
        let (own, line) = (frame_of(&frames, &id), frame_of(&frames, &hint));
        let inset = pad.map_or(0, |name| table.spacing(name));
        assert_eq!(
            line.y,
            own.y + inset + body,
            "{kind:?}: {}",
            outline(&frames)
        );
        assert_eq!(own.height, 2 * inset + body + 20, "{kind:?}");
    }
}

#[test]
fn a_tag_uses_its_complete_measured_height_without_enlarging_other_text() {
    use tessera_ui::toolkit::component::TagTone;

    let mut table = TestTable::new();
    table.text.insert(Text::CardTitle, 22);
    let tag = surface_root().child("tag");
    let label = surface_root().child("label");
    let node = |id, look| {
        TreeNode::new(id, NodeKind::Info)
            .with_look(look)
            .with_layout(LayoutSpec {
                text: Some(Text::CardTitle),
                ..spec(NodeKind::Info)
            })
    };
    let tree = Tree::new(
        TreeNode::new(surface_root(), NodeKind::Window)
            .with_child(node(tag.clone(), Look::Tag(TagTone::Brand)))
            .with_child(node(label.clone(), Look::Plain)),
    )
    .expect("ids nest");
    let frames = solve(
        &tree,
        &table,
        viewport(300, 200, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        fixed_measure(50, 20),
    );
    assert_eq!(frame_of(&frames, &tag).height, 20);
    assert_eq!(frame_of(&frames, &label).height, 22);
}

#[test]
fn a_here_pill_takes_its_measured_height_and_not_the_body_line() {
    let table = TestTable::new();
    let here = surface_root().child("here");
    let label = surface_root().child("label");
    let node = |id, look| {
        TreeNode::new(id, NodeKind::Info)
            .with_look(look)
            .with_layout(LayoutSpec {
                text: Some(Text::Body),
                ..spec(NodeKind::Info)
            })
    };
    let tree = Tree::new(
        TreeNode::new(surface_root(), NodeKind::Window)
            .with_child(node(here.clone(), Look::Here))
            .with_child(node(label.clone(), Look::Plain)),
    )
    .expect("ids nest");
    let frames = solve(
        &tree,
        &table,
        viewport(300, 200, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        fixed_measure(76, 16),
    );
    assert!(frame_of(&frames, &here).height < frame_of(&frames, &label).height);
}

#[test]
fn a_titled_row_that_names_no_text_role_stands_a_body_line_beside_its_parts() {
    // The mark's head trails its name after the pill and declares no text role: the name
    // is drawn on the body line, and the row is never shorter than that line.
    let table = TestTable::new();
    let head = surface_root().child("head");
    let node = TreeNode::new(head.clone(), NodeKind::Group)
        .with_text(tessera_ui_test_support::adapters::unchecked_text(
            "Principal",
        ))
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            trail: true,
            ..spec(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(head.child("here"), NodeKind::Info)
                .with_look(Look::Here)
                .with_layout(spec(NodeKind::Info)),
        );
    let tree = Tree::new(TreeNode::new(surface_root(), NodeKind::Window).with_child(node))
        .expect("ids nest");
    let frames = solve(
        &tree,
        &table,
        viewport(300, 200, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        fixed_measure(76, 16),
    );
    assert_eq!(
        frame_of(&frames, &head).height,
        table.text(Text::Body),
        "the name's line, not the pill's 16"
    );
}

#[test]
fn a_titled_row_wraps_its_title_at_the_width_its_parts_leave() {
    // A 300 px title beside a 200 px part in a 500 px window: the part keeps its width on the
    // row's line and the title wraps in what is left, so the row is taller than one line.
    let table = TestTable::new();
    let pad_v = table.spacing(Spacing::RowPadV);
    let row = surface_root().child("row");
    let part = row.child("part");
    let node = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_text(tessera_ui_test_support::adapters::unchecked_text(
            "A long title",
        ))
        .with_layout(spec(NodeKind::ListRow))
        .with_child(
            TreeNode::new(part.clone(), NodeKind::Button).with_layout(spec(NodeKind::Button)),
        );
    let tree = Tree::new(TreeNode::new(surface_root(), NodeKind::Window).with_child(node))
        .expect("ids nest");
    let measure = |node: &TreeNode, limit: u32| {
        if node.kind == NodeKind::Button {
            size(200u32.min(limit), 20)
        } else {
            let lines = 300u32.div_ceil(limit.max(1));
            size(300u32.min(limit), 20 * lines + 2 * pad_v)
        }
    };
    let frames = solve(
        &tree,
        &table,
        viewport(500, 600, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure,
    );
    let row_frame = frame_of(&frames, &row);
    let part_frame = frame_of(&frames, &part);
    assert!(
        row_frame.height >= 40 + 2 * pad_v,
        "the title wraps to two lines or more: row is {} px",
        row_frame.height
    );
    assert_eq!(
        part_frame.width, 200,
        "the part keeps its width on the line"
    );
    assert!(
        part_frame.y < row_frame.y + pad_v + 30,
        "the part stays on the first line, under the row pad"
    );
}

#[test]
fn at_430px_a_long_row_title_wraps_in_the_width_left_by_its_controls() {
    use std::cell::RefCell;

    let table = TestTable::new().with_spacing(Spacing::Related, 8);
    let drawn = DrawnValues::DEFAULT;
    let pad_h = drawn.shortcut_row.padding_inline;
    let pad_v = drawn.shortcut_row.padding_block;
    let gap = drawn.shortcut_row.gap.expect("shortcut row declares gap");

    let row = surface_root().child("row");
    let controls = row.child("controls");
    let recorder = controls.child("recorder");
    let change = controls.child("change");
    let node = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_look(Look::ShortcutRow)
        .with_text(tessera_ui_test_support::adapters::unchecked_text(
            "Move focused window to next area",
        ))
        .with_layout(LayoutSpec {
            compact: Compact::Keep,
            ..spec(NodeKind::ListRow)
        })
        .with_child(
            TreeNode::new(controls.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    align: Align::Center,
                    gap: Some(Spacing::Related),
                    ..spec(NodeKind::Group)
                })
                .with_child(
                    TreeNode::new(recorder.clone(), NodeKind::ShortcutRecorder)
                        .with_layout(spec(NodeKind::ShortcutRecorder)),
                )
                .with_child(
                    TreeNode::new(change.clone(), NodeKind::Button)
                        .with_layout(spec(NodeKind::Button)),
                ),
        );
    let tree = Tree::new(TreeNode::new(surface_root(), NodeKind::Window).with_child(node))
        .expect("ids nest");

    let observed = RefCell::new(Vec::new());
    let measure = |node: &TreeNode, limit: u32| match node.kind {
        NodeKind::ShortcutRecorder => size(140, 28),
        NodeKind::Button => size(80, 28),
        NodeKind::ListRow => {
            observed.borrow_mut().push((node.look, limit));
            let text_width = 360u32;
            let lines = text_width.div_ceil(limit.max(1));
            size(text_width.min(limit), 20 * lines + 2 * pad_v)
        }
        _ => size(0, 20),
    };

    let frames = solve(
        &tree,
        &table,
        viewport(430, 600, true),
        Direction::Ltr,
        &drawn,
        measure,
    );

    let controls_width = 140 + 8 + 80;
    let room = 430 - 2 * pad_h;
    let expected_title_width = room - controls_width - gap;
    let calls = observed.borrow();
    assert!(
        !calls.is_empty(),
        "solver measures the row title at the remaining width"
    );
    for &(look, limit) in calls.iter() {
        assert_eq!(
            look,
            Look::ShortcutRow,
            "title measurement preserves the row's look"
        );
        assert_eq!(
            limit, expected_title_width,
            "title wraps in the width left by the trailing controls"
        );
    }

    let row_frame = frame_of(&frames, &row);
    let controls_frame = frame_of(&frames, &controls);
    let recorder_frame = frame_of(&frames, &recorder);
    let change_frame = frame_of(&frames, &change);

    let expected_lines = 360u32.div_ceil(expected_title_width);
    assert!(expected_lines >= 2, "title wraps to multiple lines");
    assert_eq!(
        row_frame.height,
        20 * expected_lines + 2 * pad_v,
        "row grows to hold the wrapped title"
    );
    assert_eq!(controls_frame.width, controls_width);
    assert_eq!(
        controls_frame.x + controls_frame.width,
        430 - pad_h,
        "trailing controls stay right-aligned inside the row"
    );
    assert!(
        controls_frame.x >= pad_h + expected_title_width + gap,
        "controls never overlap the wrapped title column"
    );
    assert_eq!(
        recorder_frame.y, change_frame.y,
        "recorder and change stay aligned on the same line"
    );
    assert!(
        controls_frame.y >= row_frame.y + pad_v
            && controls_frame.y + controls_frame.height <= row_frame.y + row_frame.height - pad_v,
        "controls stay inside the row vertically"
    );
}

#[test]
fn a_filling_group_shares_a_wrapping_line_with_its_buttons() {
    let mut layout = LayoutSpec::of(NodeKind::Group);
    layout.axis = Axis::Horizontal;
    layout.wrap = true;
    let hint = tessera_ui::toolkit::layout::container_form(
        &layout,
        Look::Plain,
        false,
        &DrawnValues::DEFAULT,
    );
    assert!(hint.shares, "a wrapping line shares a Fill child's width");
    let cards = [
        FlowCard {
            kind: NodeKind::Group,
            layout: LayoutSpec {
                size: SizeRule::Fill,
                ..LayoutSpec::of(NodeKind::Group)
            },
        },
        FlowCard {
            kind: NodeKind::Button,
            layout: LayoutSpec::of(NodeKind::Button),
        },
    ];
    let frames = flow_frames(
        FlowCards {
            hint,
            cards: &cards,
            margin: 0,
            grid: None,
        },
        &TestTable::new(),
        &DrawnValues::DEFAULT,
        200,
        |index, limit| {
            if index == 0 {
                size(190.min(limit), if limit < 190 { 40 } else { 20 })
            } else {
                size(40, 20)
            }
        },
    );
    assert_eq!(frames[0].y, frames[1].y);
    assert_eq!(frames[1].x + frames[1].width, 200);
    assert_eq!(frames[0].height, 40);
}
/// A search field that fills its line (`flex: 1; min-width`) shares the line with a segmented
/// control that takes only what it needs: the field gets what the control leaves, never under
/// its least, and the control stands at the end of the line.
#[test]
fn a_flow_gives_each_card_the_rule_it_declares() {
    let hint = ContainerHint {
        axis: Axis::Horizontal,
        align: Align::Center,
        gap: Some(Spacing::Related),
        drawn_gap: None,
        pad: None,
        min_height: None,
        wrap: true,
        max_children_per_line: None,
        line_gap: None,
        shares: false,
        columns: None,
        trail: false,
        buttons: None,
        grid: None,
        title_gap: None,
        flush: false,
        pad_name: None,
    };
    let cards = [
        FlowCard {
            kind: NodeKind::TextField,
            layout: LayoutSpec {
                size: SizeRule::Fill,
                min_width: Some(Measure::FilterFieldMinWidth),
                ..LayoutSpec::of(NodeKind::TextField)
            },
        },
        FlowCard {
            kind: NodeKind::Group,
            layout: LayoutSpec {
                size: SizeRule::Intrinsic,
                min_width: None,
                ..LayoutSpec::of(NodeKind::Group)
            },
        },
    ];
    let table = TestTable::new().with_metric(Measure::FilterFieldMinWidth, 180);
    let gap = table.spacing(Spacing::Related);
    let rects = flow_frames(
        FlowCards {
            hint,
            cards: &cards,
            margin: 0,
            grid: None,
        },
        &table,
        &DrawnValues::DEFAULT,
        704,
        // A text field measured with no width of its own, as a native search field reports.
        |index, _| {
            if index == 0 {
                size(0, 32)
            } else {
                size(80, 26)
            }
        },
    );
    assert!(
        rects[0].width >= 180,
        "the field is under its least: {rects:?}"
    );
    assert_eq!(
        rects[0].width + gap + rects[1].width,
        704,
        "the field takes what the control leaves: {rects:?}"
    );
    assert_eq!(rects[1].width, 80, "the control keeps its width: {rects:?}");
    assert!(
        rects[1].y < rects[0].y + rects[0].height,
        "both stand on one line: {rects:?}"
    );
}

/// A table that draws the shell frames its own way, every other name as `TestTable`.
struct ShellTable;

impl TranslationTable for ShellTable {
    fn spacing(&self, name: Spacing) -> u32 {
        TestTable::new().spacing(name)
    }
    fn control_size(&self, name: ControlSize) -> u32 {
        TestTable::new().control_size(name)
    }
    fn text(&self, name: Text) -> u32 {
        TestTable::new().text(name)
    }
    fn metric(&self, name: Measure) -> u32 {
        TestTable::new().metric(name)
    }
    fn shell_frame(&self, role: tessera_ui::toolkit::layout::ShellFrame) -> u32 {
        use tessera_ui::toolkit::layout::ShellFrame;
        match role {
            ShellFrame::TreeGap => 77,
            ShellFrame::PageBlock => 13,
            _ => 0,
        }
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(tessera_ui::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(tessera_ui::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: tessera_ui::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
}

/// The tree stands the table's `TreeGap` under the search, the page the table's `PageBlock`
/// above its title; the default table keeps the tight gap while every table stands the
/// shared 22 px block above the title.
#[test]
fn the_table_names_the_shell_frames() {
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::shell::{ShellOptions, headed, page_head_id, shell_with};
    let mut root = shell_with(
        |_| true,
        SectionId::Rules,
        Some(true),
        &ShellOptions::default(),
    )
    .root()
    .clone();
    let window = NodeId::root(Surface::Preferences).child("window");
    let sidebar = window.child("sidebar");
    let content = window.child("content");
    let page_id = content.keyed("page", SectionId::Rules.id());
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let page_node = headed(
        TreeNode::new(page_id.clone(), NodeKind::Group),
        SectionId::Rules,
        &model,
        None,
    );
    let content_node = root
        .children
        .iter_mut()
        .find(|child| child.id == content)
        .expect("content");
    content_node.children.push(page_node);
    let tree = Tree::new(root).expect("the shell ids are unique and nested");
    let title = page_head_id(&page_id).child("title");
    let under_search = |frames: &[Frame]| {
        let kids = &tree.get(&sidebar).expect("sidebar").children;
        let search = frame_of(frames, &kids[0].id);
        frame_of(frames, &kids[1].id).y - (search.y + search.height)
    };
    let page_top = |frames: &[Frame]| {
        let page = frame_of(frames, &content);
        frame_of(frames, &title).y - page.y
    };
    let run = |table: &dyn Fn() -> Vec<Frame>| table();
    let own = run(&|| {
        solve(
            &tree,
            &ShellTable,
            reference_viewport(false),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            measure_at(100),
        )
    });
    let plain = solve(
        &tree,
        &TestTable::new(),
        reference_viewport(false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure_at(100),
    );
    assert_eq!(under_search(&own), 77);
    assert_eq!(
        under_search(&plain),
        TestTable::new().spacing(Spacing::Tight)
    );
    assert_eq!(page_top(&own), 13);
    // The shared 22 px block stands above the title on every table.
    assert_eq!(page_top(&plain), 22);
}

/// The page keeps `DesignValues::PAGE_TAIL` under its last row (`.page { padding-bottom: 90px }`),
/// past the margin of a titled group that ends it (`.group { margin-bottom: 22px }`); a bare
/// list that ends it keeps none (`.list`). Wide and compact alike.
#[test]
fn the_page_keeps_its_tail_under_the_last_row() {
    let table = TestTable::new();
    let group_margin = DesignValues::spacing(Spacing::Group);
    for (titled, expected) in [
        (false, DesignValues::PAGE_TAIL),
        (true, group_margin + DesignValues::PAGE_TAIL),
    ] {
        let page_id = surface_root().child("page");
        let card_id = if titled {
            page_id.child("group").child("card")
        } else {
            page_id.child("card")
        };
        let card = TreeNode::new(card_id.clone(), NodeKind::Card)
            .with_layout(LayoutSpec {
                pad: None,
                flush: true,
                size: SizeRule::Fill,
                ..spec(NodeKind::Card)
            })
            .with_child(leaf(
                &card_id,
                "row",
                LayoutSpec {
                    size: SizeRule::Fill,
                    ..spec(NodeKind::Button)
                },
            ));
        let last = if titled {
            TreeNode::new(page_id.child("group"), NodeKind::Group)
                .with_layout(LayoutSpec {
                    size: SizeRule::Fill,
                    ..spec(NodeKind::Group)
                })
                .with_heading(HeadingLevel::Two)
                .with_child(card)
        } else {
            card
        };
        let last_id = last.id.clone();
        let page = TreeNode::new(page_id.clone(), NodeKind::Page)
            .with_layout(spec(NodeKind::Page))
            .with_child(last);
        let tree = Tree::new(TreeNode::new(surface_root(), NodeKind::Window).with_child(page))
            .expect("ids nest");
        for compact in [false, true] {
            let frames = solve(
                &tree,
                &table,
                viewport(800, 600, compact),
                Direction::Ltr,
                &DrawnValues::DEFAULT,
                fixed_measure(100, 20),
            );
            let (page, last) = (frame_of(&frames, &page_id), frame_of(&frames, &last_id));
            assert_eq!(
                i64::from(page.y + page.height) - i64::from(last.y + last.height),
                i64::from(expected),
                "titled {titled}, compact {compact}: {page:?} {last:?}"
            );
        }
    }
}

/// The gap between two form rows of a group, the second with a divider.
fn form_rows_at(table: &TestTable) -> u32 {
    let group = surface_root().child("group");
    let row = |name: &'static str, divider: bool| {
        TreeNode::new(group.child(name), NodeKind::ListRow)
            .with_look(Look::FormRow)
            .with_layout(LayoutSpec {
                divider,
                ..spec(NodeKind::ListRow)
            })
    };
    let node = TreeNode::new(group.clone(), NodeKind::Group)
        .with_layout(spec(NodeKind::Group))
        .with_child(row("a", false))
        .with_child(row("b", true));
    let root = TreeNode::new(surface_root(), NodeKind::Window).with_child(node);
    let tree = Tree::new(root).expect("ids nest");
    let frames = solve(
        &tree,
        table,
        viewport(800, 600, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        fixed_measure(100, 20),
    );
    let (a, b) = (
        frame_of(&frames, &group.child("a")),
        frame_of(&frames, &group.child("b")),
    );
    b.y - a.y - a.height
}

#[test]
fn row_cards_separate_form_rows_by_tight_without_a_line() {
    let plain = TestTable::new();
    let cards = TestTable::new().with_row_cards();
    let (tight, line) = (
        cards.spacing(Spacing::Tight),
        plain.metric(Measure::Hairline),
    );
    assert_ne!(tight, line);
    // Whatever else stands between two rows is the same; only the line gives way to `Tight`.
    assert_eq!(form_rows_at(&cards) + line, form_rows_at(&plain) + tight);
}

/// The table of the tests, with the page head drawn in the shell, outside the list.
struct HeadInShell(TestTable);

impl TranslationTable for HeadInShell {
    fn spacing(&self, name: Spacing) -> u32 {
        self.0.spacing(name)
    }
    fn control_size(&self, name: ControlSize) -> u32 {
        self.0.control_size(name)
    }
    fn text(&self, name: Text) -> u32 {
        self.0.text(name)
    }
    fn metric(&self, name: Measure) -> u32 {
        self.0.metric(name)
    }
    fn page_head_in_list(&self) -> bool {
        false
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(tessera_ui::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(tessera_ui::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: tessera_ui::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn shell_frame(&self, role: tessera_ui::toolkit::layout::ShellFrame) -> u32 {
        match role {
            tessera_ui::toolkit::layout::ShellFrame::PageBlock => 22,
            tessera_ui::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(tessera_ui::toolkit::names::Spacing::Tight)
            }
            tessera_ui::toolkit::layout::ShellFrame::SelectorMargin
            | tessera_ui::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

/// A page: a head (when `headed`), then a button whose lead is the page-head gap.
fn page_with_head(headed: bool) -> (Tree, NodeId, NodeId) {
    let page = surface_root().child("page");
    let body = page.child("body");
    let mut root = TreeNode::new(page.clone(), NodeKind::Page).with_layout(spec(NodeKind::Page));
    if headed {
        root = root.with_child(
            TreeNode::new(page.child("page-head"), NodeKind::Group).with_layout(LayoutSpec {
                page_head: true,
                ..spec(NodeKind::Group)
            }),
        );
    }
    let layout = LayoutSpec {
        lead: Some(Spacing::Head),
        ..spec(NodeKind::Button)
    };
    let root = root.with_child(leaf(&page, "body", layout));
    (Tree::new(root).expect("ids nest"), page, body)
}

fn page_frames(tree: &Tree, table: &impl TranslationTable) -> Vec<Frame> {
    solve(
        tree,
        table,
        viewport(800, 600, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        fixed_measure(50, 20),
    )
}

#[test]
fn page_head_outside_the_list_leaves_the_first_block_at_the_top() {
    let (headed, page, body) = page_with_head(true);
    let (bare, _, _) = page_with_head(false);
    let table = TestTable::new();

    let shown = page_frames(&headed, &table);
    let head = frame_of(&shown, &page.child("page-head"));
    assert_eq!(
        frame_of(&shown, &body).y,
        head.y + head.height + table.spacing(Spacing::Head),
        "the default table counts the head: {}",
        outline(&shown)
    );

    let outside = page_frames(&headed, &HeadInShell(table.clone()));
    let alone = page_frames(&bare, &table);
    assert!(
        outside
            .iter()
            .all(|frame| frame.id != page.child("page-head")),
        "the head has no frame: {}",
        outline(&outside)
    );
    assert_eq!(
        frame_of(&outside, &body).y,
        frame_of(&alone, &body).y,
        "{}",
        outline(&outside)
    );
}

#[test]
fn the_line_above_a_knobs_group_is_inside_its_box_not_before_it() {
    let window = surface_root();
    let drawn = DrawnValues::DEFAULT;
    let group = |look, divided| {
        TreeNode::new(window.child("group"), NodeKind::Group)
            .with_look(look)
            .with_layout(LayoutSpec {
                divider: divided,
                divider_pad: Some(Spacing::RowPadV),
                ..spec(NodeKind::Group)
            })
            .with_child(leaf(&window.child("group"), "inner", spec(NodeKind::Info)))
    };
    let solve_with = |look, divided| {
        let root = TreeNode::new(window.clone(), NodeKind::Window)
            .with_layout(LayoutSpec {
                gap: None,
                ..spec(NodeKind::Window)
            })
            .with_child(leaf(&window, "above", spec(NodeKind::Info)))
            .with_child(group(look, divided));
        solve(
            &Tree::new(root).expect("ids nest"),
            &TestTable::new(),
            viewport(300, 300, false),
            Direction::Ltr,
            &drawn,
            fixed_measure(10, 10),
        )
    };
    let table = TestTable::new();
    for look in [Look::Knobs, Look::Actions] {
        let top = drawn.look_top(look);
        assert!(top > 0, "{look:?}");
        assert_eq!(
            divider_space(&group(look, true), &table, &drawn),
            0,
            "{look:?} keeps its line inside its box"
        );

        let boxed = solve_with(look, true);
        let above = *frame_of(&boxed, &window.child("above"));
        let group_frame = *frame_of(&boxed, &window.child("group"));
        assert_eq!(
            group_frame.y,
            above.y + above.height,
            "{look:?}: {}",
            outline(&boxed)
        );
        let inner = *frame_of(&boxed, &window.child("group").child("inner"));
        assert_eq!(
            inner.y,
            group_frame.y + top,
            "{look:?}: {}",
            outline(&boxed)
        );
    }

    // A group with no box of its own still takes the line before it.
    let expected_divider = table.metric(Measure::Hairline) + table.spacing(Spacing::RowPadV);
    assert_eq!(
        divider_space(&group(Look::Boxed, true), &table, &drawn),
        expected_divider
    );
    let plain = solve_with(Look::Boxed, true);
    let plain_group = *frame_of(&plain, &window.child("group"));
    let plain_above = *frame_of(&plain, &window.child("above"));
    assert_eq!(
        plain_group.y,
        plain_above.y + plain_above.height + expected_divider
    );
}

/// A number drawn as a knob line stacks its title over the control, and takes the width it has.
#[test]
fn a_knob_line_number_stacks_its_title_over_the_control() {
    let table = TestTable::new();
    let number = surface_root().child("knob");
    let node = TreeNode::new(number.clone(), NodeKind::Number)
        .with_text(tessera_ui_test_support::adapters::unchecked_text("ratio"))
        .with_look(Look::KnobLine)
        .with_layout(spec(NodeKind::Number));
    let root = TreeNode::new(surface_root(), NodeKind::Window).with_child(node);
    let tree = Tree::new(root).expect("ids nest");
    let frames = solve(
        &tree,
        &table,
        viewport(600, 600, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| size(120.min(limit), 28),
    );
    let frame = frame_of(&frames, &number);
    assert_eq!(frame.width, 600, "spans the available width");
    assert_eq!(
        frame.height,
        table.text(Text::Body) + table.spacing(Spacing::Help) + 28,
        "the title line, the help gap, the control"
    );
}

/// A range knob inside a divided knobs group stacks its label above its slider across the group
/// width, while the group's divider and top padding stay inside the group box.
#[test]
fn a_range_knob_stacks_its_label_and_slider_inside_a_knobs_group() {
    let table = TestTable::new();
    let drawn = DrawnValues::DEFAULT;
    let window = surface_root();
    let knobs = window.child("knobs");
    let range = knobs.child("ratio");
    let slider_height = 20;
    let range_node = TreeNode::new(range.clone(), NodeKind::Number)
        .with_text(tessera_ui_test_support::adapters::unchecked_text(
            "main pane ratio",
        ))
        .with_state(NodeState::Number(NumberState {
            value: 50,
            low: 20,
            high: 80,
            step: 5,
            draft: None,
        }))
        .with_look(Look::KnobLine)
        .with_layout(LayoutSpec {
            span: Span::Full,
            ..spec(NodeKind::Number)
        });
    let knobs_group = TreeNode::new(knobs.clone(), NodeKind::Group)
        .with_look(Look::Knobs)
        .with_layout(LayoutSpec {
            divider: true,
            ..spec(NodeKind::Group)
        })
        .with_child(range_node);
    let root = TreeNode::new(window.clone(), NodeKind::Window)
        .with_layout(LayoutSpec {
            gap: None,
            ..spec(NodeKind::Window)
        })
        .with_child(leaf(&window, "above", spec(NodeKind::Info)))
        .with_child(knobs_group);
    let tree = Tree::new(root).expect("ids nest");
    let frames = solve(
        &tree,
        &table,
        viewport(400, 600, false),
        Direction::Ltr,
        &drawn,
        |node, limit| {
            if node.kind == NodeKind::Number {
                size(76.min(limit), slider_height)
            } else {
                size(100.min(limit), 18)
            }
        },
    );

    let above = *frame_of(&frames, &window.child("above"));
    let group_frame = *frame_of(&frames, &knobs);
    let range_frame = *frame_of(&frames, &range);
    let top = drawn.look_top(Look::Knobs);
    let expected_range_height =
        table.text(Text::Body) + table.spacing(Spacing::Help) + slider_height;

    assert_eq!(
        group_frame.y,
        above.y + above.height,
        "no extra divider room before the knobs group: {}",
        outline(&frames)
    );
    assert_eq!(
        range_frame.y,
        group_frame.y + top,
        "divider and top padding stay inside the knobs box: {}",
        outline(&frames)
    );
    assert_eq!(range_frame.width, group_frame.width);
    assert_eq!(
        range_frame.height, expected_range_height,
        "label stacked over slider control"
    );
    assert_eq!(
        group_frame.height,
        top + expected_range_height,
        "group height counts its top padding and stacked range knob once"
    );
}

/// A list row holds its parts in from its edges by the shared list-row padding, not by a
/// table override of the old row-pad names.
#[test]
fn a_list_row_pads_its_parts_by_the_row_pads() {
    let table = TestTable::new();
    let row = surface_root().child("padded");
    let part = TreeNode::new(row.child("part"), NodeKind::Info)
        .with_text(tessera_ui_test_support::adapters::unchecked_text("part"));
    let list = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_layout(spec(NodeKind::ListRow))
        .with_child(part);
    let root = TreeNode::new(surface_root(), NodeKind::Window).with_child(list);
    let tree = Tree::new(root).expect("ids nest");
    let frames = solve(
        &tree,
        &table,
        viewport(600, 600, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| size(100.min(limit), 20),
    );
    let (row_frame, part_frame) = (
        frame_of(&frames, &row),
        frame_of(&frames, &row.child("part")),
    );
    let pad = DrawnValues::list_row().padding;
    assert_eq!(part_frame.x - row_frame.x, pad.inline, "the side pad");
    assert_eq!(part_frame.y - row_frame.y, pad.block, "the row pad above");
    assert_ne!(pad.inline, table.spacing(Spacing::RowPadH));
    assert_ne!(pad.block, table.spacing(Spacing::RowPadV));
}

/// A title measurement includes its row's own vertical padding, as the native provider draws it.
#[test]
fn a_titled_list_row_counts_its_native_measurement_and_row_pad_once() {
    let table = TestTable::new()
        .with_spacing(Spacing::RowPadV, 10)
        .with_metric(Measure::SingleRowHeight, 50);
    let row = surface_root().child("measured");
    let title = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_text(tessera_ui_test_support::adapters::unchecked_text("title"))
        .with_layout(spec(NodeKind::ListRow))
        .with_child(TreeNode::new(row.child("part"), NodeKind::Button));
    let tree = Tree::new(TreeNode::new(surface_root(), NodeKind::Window).with_child(title))
        .expect("ids nest");

    for (native_height, expected_height) in [(70, 70), (50, 50)] {
        let frames = solve(
            &tree,
            &table,
            viewport(600, 600, false),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |node, limit| {
                let height = if node.kind == NodeKind::ListRow {
                    native_height
                } else {
                    20
                };
                size(100.min(limit), height)
            },
        );

        assert_eq!(frame_of(&frames, &row).height, expected_height);
    }
}

/// A picture of a row keeps its grid in a stretching flow, on both axes: a sibling still takes
/// the room, the picture does not.
#[test]
fn a_diagram_keeps_its_size_in_a_stretching_flow_where_its_sibling_stretches() {
    for axis in [Axis::Horizontal, Axis::Vertical] {
        let group = surface_root().child("group");
        let diagram = group.child("diagram");
        let sibling = group.child("sibling");
        let root = TreeNode::new(surface_root(), NodeKind::Window).with_child(
            TreeNode::new(group.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis,
                    align: Align::Stretch,
                    ..spec(NodeKind::Group)
                })
                .with_child(
                    TreeNode::new(diagram.clone(), NodeKind::Diagram)
                        .with_layout(spec(NodeKind::Diagram)),
                )
                .with_child(
                    TreeNode::new(sibling.clone(), NodeKind::Entry)
                        .with_layout(spec(NodeKind::Entry)),
                ),
        );
        let frames = solve(
            &Tree::new(root).expect("ids nest"),
            &TestTable::new(),
            viewport(1000, 3000, false),
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |node, _| match node.kind {
                NodeKind::Diagram => size(240, 100),
                _ => size(300, 180),
            },
        );
        let (picture, other) = (frame_of(&frames, &diagram), frame_of(&frames, &sibling));
        assert_eq!(
            (picture.width, picture.height),
            (240, 100),
            "{axis:?}: {}",
            outline(&frames)
        );
        match axis {
            Axis::Horizontal => assert_eq!(other.height, 180, "{}", outline(&frames)),
            Axis::Vertical => assert!(other.width > 300, "{}", outline(&frames)),
        }
    }
}

#[test]
fn stretches_across_respects_kind_and_full_span() {
    for axis in [Axis::Horizontal, Axis::Vertical] {
        assert!(!stretches_across(
            Align::Stretch,
            axis,
            NodeKind::Diagram,
            Span::Content,
        ));
        assert!(stretches_across(
            Align::Stretch,
            axis,
            NodeKind::Entry,
            Span::Content,
        ));
        assert!(stretches_across(
            Align::Start,
            axis,
            NodeKind::Diagram,
            Span::Full,
        ));
        assert!(stretches_across(
            Align::Start,
            axis,
            NodeKind::Button,
            Span::Full,
        ));
        assert!(stretches_across(
            Align::Start,
            axis,
            NodeKind::Entry,
            Span::Full,
        ));
    }
    assert!(stretches_across(
        Align::Stretch,
        Axis::Horizontal,
        NodeKind::Button,
        Span::Content,
    ));
    assert!(!stretches_across(
        Align::Stretch,
        Axis::Vertical,
        NodeKind::Button,
        Span::Content,
    ));
}
