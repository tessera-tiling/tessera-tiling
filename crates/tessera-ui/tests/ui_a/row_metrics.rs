// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Size, Viewport, solve};
use tessera_ui::toolkit::names::{Measure, Spacing, Text};
use tessera_ui_test_support::test_support::FlatTable;

/// Everything a row does not read is zero, so its height is the sum of what it reads.
fn table_with(row_description: u32, help: u32) -> FlatTable {
    FlatTable::new(0, 32, 0, 0)
        .with_spacing(Spacing::RowPadH, 12)
        .with_spacing(Spacing::Related, 12)
        .with_spacing(Spacing::RowPadV, 10)
        // Distinct from the row-description gap: a row that reads the help gap fails.
        .with_spacing(Spacing::Help, help)
        .with_spacing(Spacing::RowDescription, row_description)
        .with_text(Text::Body, 19)
        .with_text(Text::Caption, 17)
        .with_metric(Measure::MinTextWidth, 100)
        .with_metric(Measure::MinRowHeight, 44)
}

fn table() -> FlatTable {
    table_with(2, 13)
}

/// The top of the description of a described row stacked by the narrow form, in the room of
/// `table`: the row turns vertical, as `.row.stack` does.
fn stacked_description_top(table: &FlatTable) -> u32 {
    let window = NodeId::root(Surface::Preferences).child("window");
    let row = window.child("row");
    let description = row.child("description");
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window).with_child(
            TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_text(tessera_ui_test_support::adapters::unchecked_text(
                    "ui-test-title",
                ))
                .with_children([
                    TreeNode::new(description.clone(), NodeKind::Note),
                    TreeNode::new(row.child("switch"), NodeKind::Switch),
                ]),
        ),
    )
    .expect("ids nest");
    let frames = solve(
        &tree,
        table,
        Viewport {
            size: Size {
                width: 402,
                height: 300,
            },
            compact: true,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| Size {
            width: (if node.kind == NodeKind::Switch {
                40
            } else {
                160
            })
            .min(limit),
            height: if node.kind == NodeKind::Note { 17 } else { 19 },
        },
    );
    frames
        .iter()
        .find(|frame| frame.id == description)
        .expect("description frame")
        .rect
        .y
}

#[test]
fn a_stacked_row_stands_its_description_the_row_description_gap_under_the_title() {
    let zero = stacked_description_top(&table_with(0, 13));
    let two = stacked_description_top(&table_with(2, 13));
    assert_eq!(
        two - zero,
        2,
        "the description stands the row-description gap under the title"
    );
    assert_eq!(
        stacked_description_top(&table_with(2, 29)),
        two,
        "the help gap is not the row's"
    );
    assert_eq!(
        stacked_description_top(&table_with(40, 13)) - zero,
        40,
        "the row reads the row-description token, not a constant"
    );
}

#[test]
fn described_row_matches_measured_height_at_both_widths() {
    let window = NodeId::root(Surface::Preferences).child("window");
    let row = window.child("row");
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window).with_child(
            TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_text(tessera_ui_test_support::adapters::unchecked_text(
                    "ui-test-title",
                ))
                .with_children([
                    TreeNode::new(row.child("description"), NodeKind::Note),
                    TreeNode::new(row.child("switch"), NodeKind::Switch),
                ]),
        ),
    )
    .expect("ids nest");

    // Measured row: 57.81 logical pixels at 430 and 1120.
    for width in [402, 704] {
        let frames = solve(
            &tree,
            &table(),
            Viewport {
                size: Size { width, height: 300 },
                compact: false,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |node, limit| Size {
                width: (if node.kind == NodeKind::Switch {
                    40
                } else {
                    160
                })
                .min(limit),
                height: if node.kind == NodeKind::Note { 17 } else { 19 },
            },
        );
        let height = frames
            .iter()
            .find(|frame| frame.id == row)
            .expect("row frame")
            .rect
            .height;
        assert!(
            height.abs_diff(58) <= 1,
            "width {width}: row height {height}"
        );
    }
}
