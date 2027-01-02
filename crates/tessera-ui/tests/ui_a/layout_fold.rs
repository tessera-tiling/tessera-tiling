// SPDX-License-Identifier: GPL-3.0-or-later
//! An open fold keeps a header row of its own: the body stands under it, and a closed fold
//! stays one row high.

use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Frame, Size, Viewport, solve};
use tessera_ui::toolkit::names::{Measure, Spacing, Text};
use tessera_ui_test_support::test_support::FlatTable;

const ROW: u32 = 71;

/// Only the row height, one body line and the control padding count, so the fold is the sum of them.
fn table() -> FlatTable {
    FlatTable::new(0, 10, 0, 0)
        .with_spacing(Spacing::ControlPadV, 10)
        .with_text(Text::Body, 14)
        .with_metric(Measure::MinRowHeight, ROW)
}

fn frames(open: bool) -> (Vec<Frame>, NodeId, NodeId) {
    let window = NodeId::root(Surface::Preferences);
    let fold = window.child("fold");
    let row = fold.child("row");
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window).with_child(
            TreeNode::new(fold.clone(), NodeKind::Fold)
                .with_state(NodeState::Checked(open))
                .with_child(TreeNode::new(row.clone(), NodeKind::ListRow)),
        ),
    )
    .expect("ids nest");
    let frames = solve(
        &tree,
        &table(),
        Viewport {
            size: Size {
                width: 200,
                height: 400,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, _| Size {
            width: 10,
            height: 10,
        },
    );
    (frames, fold, row)
}

fn rect(frames: &[Frame], id: &NodeId) -> tessera_ui::toolkit::layout::Rect {
    frames.iter().find(|f| &f.id == id).expect("frame").rect
}

#[test]
fn the_body_of_an_open_fold_stands_under_its_header_row() {
    let (frames, fold, row) = frames(true);
    let fold = rect(&frames, &fold);
    let row = rect(&frames, &row);
    assert_eq!(row.y, fold.y + ROW, "row {row:?} under fold {fold:?}");
    assert!(fold.height >= ROW + row.height);
}

#[test]
fn a_closed_fold_is_one_row_high() {
    let (frames, fold, row) = frames(false);
    assert_eq!(rect(&frames, &fold).height, ROW);
    assert!(frames.iter().all(|f| f.id != row));
}
