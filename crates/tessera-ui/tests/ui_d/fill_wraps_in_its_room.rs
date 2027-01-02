// SPDX-License-Identifier: GPL-3.0-or-later
//! A child that takes the room its siblings leave (`SizeRule::Fill`) wraps its own children at
//! that room: the height of its parent is the one it has once placed, so what wraps is never
//! left out of it (the texts beside the mark of the About card).

use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, Direction, Frame, LayoutSpec, Rect, Size, SizeRule, Viewport, solve,
};
use tessera_ui::toolkit::names::Measure;
use tessera_ui_test_support::test_support::FlatTable;

/// A 100 wide mark and nothing else.
fn table() -> FlatTable {
    FlatTable::new(0, 32, 0, 0).with_metric(Measure::BrandMarkSize, 100)
}

fn rect<'a>(frames: &'a [Frame], id: &NodeId) -> &'a Rect {
    &frames
        .iter()
        .find(|frame| &frame.id == id)
        .unwrap_or_else(|| panic!("no frame for {id}"))
        .rect
}

#[test]
fn the_parent_of_a_filling_column_holds_what_wraps_in_the_room_the_mark_leaves() {
    let window = NodeId::root(Surface::Preferences).child("window");
    let head = window.child("head");
    let texts = head.child("texts");
    let chips = texts.child("chips");
    let chip = |name: &'static str| TreeNode::new(chips.child(name), NodeKind::Info);
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window).with_child(
            TreeNode::new(head.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(
                    TreeNode::new(head.child("mark"), NodeKind::Diagram).with_layout(LayoutSpec {
                        size: SizeRule::Metric(Measure::BrandMarkSize),
                        ..LayoutSpec::of(NodeKind::Diagram)
                    }),
                )
                .with_child(
                    TreeNode::new(texts.clone(), NodeKind::Group)
                        .with_layout(LayoutSpec {
                            size: SizeRule::Fill,
                            ..LayoutSpec::of(NodeKind::Group)
                        })
                        .with_child(
                            TreeNode::new(chips.clone(), NodeKind::Group)
                                .with_layout(LayoutSpec {
                                    axis: Axis::Horizontal,
                                    wrap: true,
                                    ..LayoutSpec::of(NodeKind::Group)
                                })
                                .with_children([chip("a"), chip("b"), chip("c"), chip("d")]),
                        ),
                ),
        ),
    )
    .expect("ids nest");
    // Four chips of 70 fit one line of the 300 wide window, not of the 200 the mark leaves.
    let frames = solve(
        &tree,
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
        |_, limit| Size {
            width: 70.min(limit),
            height: 20,
        },
    );
    let (head, texts, chips) = (
        rect(&frames, &head),
        rect(&frames, &texts),
        rect(&frames, &chips),
    );
    assert_eq!(chips.height, 40, "the chips wrap in the room of the texts");
    assert_eq!(texts.height, chips.height, "the texts hold the chips");
    assert!(head.height >= texts.height, "the head holds the texts");
}
