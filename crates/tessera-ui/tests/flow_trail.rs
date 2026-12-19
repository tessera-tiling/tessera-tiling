// SPDX-License-Identifier: GPL-3.0-or-later
//! The children of a titled row keep the title clear: they sit at the row's trailing edge,
//! where an untitled row's children already sit.

use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Direction, Frame, LayoutSpec, Rect, Size, TranslationTable, Viewport, solve,
};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui_test_support::test_support::FlatTable;

/// One value per kind of name, so a name read for another one shows.
fn table() -> FlatTable {
    FlatTable::new(9, 32, 19, 44)
}

const fn spec(kind: NodeKind) -> LayoutSpec {
    LayoutSpec::of(kind)
}

fn frame_of<'a>(frames: &'a [Frame], id: &NodeId) -> &'a Rect {
    &frames
        .iter()
        .find(|frame| &frame.id == id)
        .unwrap_or_else(|| panic!("no frame for {id}"))
        .rect
}

/// The intrinsic size of a control, wrapped when it does not fit the width it is given.
fn measure(node: &TreeNode, limit: u32) -> Size {
    let (width, height) = match node.kind {
        NodeKind::Info => (500, 20),
        NodeKind::Button => (60, 20),
        _ => (40, 20),
    };
    Size {
        width: width.min(limit),
        height,
    }
}

#[test]
fn a_titled_row_puts_its_children_after_its_title_at_an_untitled_rows_children_x() {
    let window = NodeId::root(Surface::Preferences).child("window");
    let titled = window.child("titled");
    let untitled = window.child("untitled");
    let label = untitled.child("label");
    let titled_row = TreeNode::new(titled.clone(), NodeKind::ListRow)
        .with_layout(spec(NodeKind::ListRow))
        .with_text(tessera_ui_test_support::adapters::unchecked_text(
            "ui-test-row-title",
        ))
        .with_children([
            TreeNode::new(titled.child("first"), NodeKind::Button)
                .with_layout(spec(NodeKind::Button)),
            TreeNode::new(titled.child("second"), NodeKind::Entry)
                .with_layout(spec(NodeKind::Entry)),
        ]);
    let untitled_row = TreeNode::new(untitled.clone(), NodeKind::ListRow)
        .with_layout(spec(NodeKind::ListRow))
        .with_children([
            TreeNode::new(label.clone(), NodeKind::Info).with_layout(spec(NodeKind::Info)),
            TreeNode::new(untitled.child("first"), NodeKind::Button)
                .with_layout(spec(NodeKind::Button)),
            TreeNode::new(untitled.child("second"), NodeKind::Entry)
                .with_layout(spec(NodeKind::Entry)),
        ]);
    let root = TreeNode::new(window, NodeKind::Window).with_children([titled_row, untitled_row]);
    let frames = solve(
        &Tree::new(root).expect("ids nest"),
        &table(),
        Viewport {
            size: Size {
                width: 300,
                height: 300,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure,
    );

    let titled_first = frame_of(&frames, &titled.child("first"));
    let titled_second = frame_of(&frames, &titled.child("second"));
    let label = frame_of(&frames, &label);
    let untitled_first = frame_of(&frames, &untitled.child("first"));
    let untitled_second = frame_of(&frames, &untitled.child("second"));
    let gap = table().spacing(Spacing::Related);

    // The label of the untitled row stands where the title of the titled row is.
    assert_eq!(titled_first.x, label.x + label.width + gap);
    assert_eq!(titled_first.x, untitled_first.x);
    assert_eq!(titled_second.x, untitled_second.x);
}
