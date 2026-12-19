// SPDX-License-Identifier: GPL-3.0-or-later
//! Core layout declarations. The core decides what a library used to choose again: the margin
//! of a card in the solved layout and in the realized node; the end a sticky child keeps to;
//! the alignment of a text; and the room a dialog is limited to.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{Look, NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Align, Direction, LayoutSpec, Rect, Size, SizeRule, Viewport, dialog_size_within, solve,
    space_before,
};
use tessera_ui::toolkit::names::Measure;
use tessera_ui_test_support::test_support::FlatTable;

/// Zero spacing and text, so a dialog is only the size its measures declare.
fn table() -> FlatTable {
    FlatTable::new(0, 10, 0, 0)
        .with_metric(Measure::WideDialogWidth, 640)
        .with_metric(Measure::FormDialogMinHeight, 900)
}

fn root() -> NodeId {
    NodeId::root(Surface::Preferences)
}

fn node(key: &'static str, kind: NodeKind) -> TreeNode {
    TreeNode::new(root().child(key), kind)
}

/// The drawn values of a library that draws a card and a strip with numbers no default has,
/// so a read of the default shows.
fn drawn() -> DrawnValues {
    let mut drawn = DrawnValues::DEFAULT;
    drawn.card.margin = 13;
    drawn.card.padding_inline = 7;
    drawn.card.padding_block = 3;
    drawn.banner.margin = 5;
    drawn
}

fn resolved(node: &TreeNode, drawn: DrawnValues) -> ResolvedNode {
    ResolvedNode::of(
        node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        }),
        &Localizer::with_locale("en"),
        Rc::new(drawn),
    )
}

fn frame_of(tree: &Tree, id: &NodeId, compact: bool, drawn: &DrawnValues) -> Rect {
    solve(
        tree,
        &table(),
        Viewport {
            size: Size {
                width: 200,
                height: 200,
            },
            compact,
        },
        Direction::Ltr,
        drawn,
        |_, _| Size {
            width: 10,
            height: 10,
        },
    )
    .iter()
    .find(|frame| &frame.id == id)
    .expect("the node has a frame")
    .rect
}

#[test]
fn the_solved_card_and_the_realized_card_share_the_drawn_margin() {
    let drawn = drawn();
    let window = root();
    let card = window.child("card");
    let button = card.child("button");
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window).with_child(
            TreeNode::new(card.clone(), NodeKind::Card)
                .with_child(TreeNode::new(button.clone(), NodeKind::Button)),
        ),
    )
    .expect("ids nest");
    let card_node = tree.get(&card).expect("the card is declared");
    let margin = resolved(card_node, drawn).margin;
    assert_eq!(margin, 13);

    let placed = frame_of(&tree, &card, false, &drawn);
    assert_eq!((placed.x, placed.y), (margin, margin));
    assert_eq!(placed.width, 200 - 2 * margin);
    // The padding inside is the drawn one as well.
    let inner = frame_of(&tree, &button, false, &drawn);
    assert_eq!((inner.x, inner.y), (margin + 7, margin + 3));
}

#[test]
fn the_solved_banner_and_the_realized_one_share_the_drawn_margin() {
    let drawn = drawn();
    let window = root();
    let banner = window.child("banner");
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window)
            .with_child(TreeNode::new(banner.clone(), NodeKind::Banner)),
    )
    .expect("ids nest");
    let margin = resolved(tree.get(&banner).expect("declared"), drawn).margin;
    assert_eq!(margin, 5);
    let placed = frame_of(&tree, &banner, false, &drawn);
    assert_eq!((placed.x, placed.y), (margin, margin));
}

/// A group with `Look::Tester` (drawn on the card surface) is a card to the eye,
/// so it keeps the margin of a card, in the solved layout and in the realized node.
#[test]
fn a_group_drawn_on_the_card_surface_keeps_the_margin_of_a_card() {
    let drawn = drawn();
    let tester = root().child("tester");
    let after = root().child("after");
    let tree = window_of([
        TreeNode::new(tester.clone(), NodeKind::Group).with_look(Look::Tester),
        TreeNode::new(after.clone(), NodeKind::Button),
    ]);
    let margin = resolved(tree.get(&tester).expect("declared"), drawn).margin;
    assert_eq!(margin, 13);
    let (placed, next) = (
        frame_of(&tree, &tester, false, &drawn),
        frame_of(&tree, &after, false, &drawn),
    );
    assert_eq!((placed.x, placed.y), (margin, margin));
    assert_eq!(placed.width, 200 - 2 * margin);
    assert_eq!(next.y - bottom(placed), margin);
    // A group of no drawn look keeps none.
    let plain = window_of([TreeNode::new(tester.clone(), NodeKind::Group)]);
    assert_eq!(
        resolved(plain.get(&tester).expect("declared"), drawn).margin,
        0
    );
    assert_eq!(frame_of(&plain, &tester, false, &drawn).x, 0);
}

/// The window of `children`, each a node of the window.
fn window_of(children: impl IntoIterator<Item = TreeNode>) -> Tree {
    Tree::new(TreeNode::new(root(), NodeKind::Window).with_children(children)).expect("ids nest")
}

fn bottom(rect: Rect) -> u32 {
    rect.y + rect.height
}

#[test]
fn a_cards_margin_stands_inside_its_parent_and_between_it_and_its_siblings() {
    let drawn = drawn();
    let space = |tree: &Tree, index| space_before(tree.root(), index, &table(), &drawn, false);
    let card = root().child("card");
    let after = root().child("after");

    // Beside a sibling, the margin of the card is the space between them.
    let siblings = window_of([
        TreeNode::new(card.clone(), NodeKind::Card),
        TreeNode::new(after.clone(), NodeKind::Button),
    ]);
    let (placed, next) = (
        frame_of(&siblings, &card, false, &drawn),
        frame_of(&siblings, &after, false, &drawn),
    );
    assert_eq!(next.y - bottom(placed), 13);
    assert_eq!(space(&siblings, 1), 13);

    // A group that ends in a card holds the margin at its own end: nothing stands after it.
    let group = root().child("group");
    let inner = group.child("card");
    let ends_in_card = window_of([
        TreeNode::new(group.clone(), NodeKind::Group).with_children([
            TreeNode::new(group.child("button"), NodeKind::Button),
            TreeNode::new(inner.clone(), NodeKind::Card),
        ]),
        TreeNode::new(after.clone(), NodeKind::Button),
    ]);
    let (held, framed, next) = (
        frame_of(&ends_in_card, &group, false, &drawn),
        frame_of(&ends_in_card, &inner, false, &drawn),
        frame_of(&ends_in_card, &after, false, &drawn),
    );
    assert_eq!(bottom(held) - bottom(framed), 13);
    assert_eq!(next.y, bottom(held));
    assert_eq!(space(&ends_in_card, 1), 0);
}

#[test]
fn a_sticky_child_keeps_to_the_end_of_the_capped_list_and_follows_the_rows_otherwise() {
    let drawn = drawn();
    let list = root().child("list");
    let add = list.child("add");
    let last = list.keyed("row", "9");
    let rows =
        (0..10).map(|place| TreeNode::new(list.keyed("row", place.to_string()), NodeKind::Button));
    let tree = window_of([TreeNode::new(list.clone(), NodeKind::List)
        .with_layout(LayoutSpec {
            compact_max_height: Some(50),
            scrolls: true,
            ..LayoutSpec::of(NodeKind::List)
        })
        .with_children(rows)
        .with_child(
            TreeNode::new(add.clone(), NodeKind::Button).with_layout(LayoutSpec {
                sticky: true,
                ..LayoutSpec::of(NodeKind::Button)
            }),
        )]);

    // Narrow, the rows run past the cap of the list and scroll; the add row stays at its foot.
    let (capped, foot) = (
        frame_of(&tree, &list, true, &drawn),
        frame_of(&tree, &add, true, &drawn),
    );
    assert_eq!(capped.height, 50);
    assert_eq!(bottom(foot), bottom(capped));
    // Wide, the list holds every row and the add row follows the last.
    let (row, foot) = (
        frame_of(&tree, &last, false, &drawn),
        frame_of(&tree, &add, false, &drawn),
    );
    assert_eq!(foot.y, bottom(row));
}

#[test]
fn a_text_aligns_at_the_start_in_both_forms_but_the_value_of_a_choice() {
    for kind in [
        NodeKind::Note,
        NodeKind::Info,
        NodeKind::Feedback,
        NodeKind::Hud,
        NodeKind::ListRow,
        NodeKind::Fold,
        NodeKind::Header,
        NodeKind::NavItem,
        NodeKind::Button,
        NodeKind::Entry,
    ] {
        let layout = LayoutSpec::of(kind);
        assert_eq!(layout.text_align_in(false), Align::Start, "{kind:?} wide");
        assert_eq!(layout.text_align_in(true), Align::Start, "{kind:?} compact");
    }
    // The value of a row sits at the end beside its title and at the start under it.
    let choice = resolved(&node("choice", NodeKind::Choice), drawn());
    assert_eq!(choice.layout.text_align_in(false), Align::End);
    assert_eq!(choice.layout.text_align_in(true), Align::Start);
}

fn dialog() -> LayoutSpec {
    LayoutSpec {
        size: SizeRule::Metric(Measure::WideDialogWidth),
        min_height: Some(Measure::FormDialogMinHeight),
        ..LayoutSpec::of(NodeKind::Dialog)
    }
}

#[test]
fn a_dialog_with_no_output_for_its_owner_keeps_the_size_the_core_declares() {
    let declared = Size {
        width: 640,
        height: 900,
    };
    assert_eq!(dialog_size_within(&dialog(), &table(), None), declared);
    let area = Size {
        width: 500,
        height: 400,
    };
    assert_eq!(dialog_size_within(&dialog(), &table(), Some(area)), area);
    // No area invents an extent for a dialog that takes its content's.
    assert_eq!(
        dialog_size_within(&LayoutSpec::of(NodeKind::Dialog), &table(), None),
        Size {
            width: 0,
            height: 0
        }
    );
}

/// A table whose hairline is one point: the line of a divider takes room.
fn hairline_table() -> FlatTable {
    FlatTable::new(0, 10, 0, 0).with_metric(Measure::Hairline, 1)
}

#[test]
fn the_first_row_of_a_fold_keeps_its_line_under_the_header() {
    let drawn = drawn();
    let lined = |id: NodeId| {
        TreeNode::new(id, NodeKind::ListRow).with_layout(LayoutSpec {
            divider: true,
            ..LayoutSpec::of(NodeKind::ListRow)
        })
    };
    // `.fold>summary` stands above `.fold>.row`: the first row is set apart from it.
    let fold = node("fold", NodeKind::Fold).with_child(lined(root().child("fold").child("row")));
    assert_eq!(space_before(&fold, 0, &hairline_table(), &drawn, false), 1);
    // A plain group has nothing above its first row: no line there.
    let group =
        node("group", NodeKind::Group).with_child(lined(root().child("group").child("row")));
    assert_eq!(space_before(&group, 0, &hairline_table(), &drawn, false), 0);
}
