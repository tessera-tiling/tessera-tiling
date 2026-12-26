// SPDX-License-Identifier: GPL-3.0-or-later
//! Core layout commands. The core decides what a library used to work out again.
//! These are the dialog inside the visible area, the margin of a card and the room around a group,
//! and the width the name of an Areas card takes.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::areas::{board_layout, board_layout_of};
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, Columns, Direction, LayoutSpec, Rect, RowForm, Size, SizeRule, Viewport, WindowSpec,
    dialog_size_within, row_form, solve,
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

/// A window with one dialog over it: 640 wide and at least 900 high, with a button inside.
fn window_with_dialog() -> Tree {
    let dialog = root().child("dialog");
    let dialog = TreeNode::new(dialog.clone(), NodeKind::Dialog)
        .with_layout(LayoutSpec {
            size: SizeRule::Metric(Measure::WideDialogWidth),
            min_height: Some(Measure::FormDialogMinHeight),
            ..LayoutSpec::of(NodeKind::Dialog)
        })
        .with_child(TreeNode::new(dialog.child("ok"), NodeKind::Button));
    Tree::new(TreeNode::new(root(), NodeKind::Window).with_child(dialog)).expect("unique ids")
}

fn dialog_frame(viewport: Size) -> Rect {
    let tree = window_with_dialog();
    let frames = solve(
        &tree,
        &table(),
        WindowSpec::PREFERENCES.viewport(viewport),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, _| Size {
            width: 10,
            height: 10,
        },
    );
    let id = root().child("dialog");
    frames
        .iter()
        .find(|frame| frame.id == id)
        .expect("the dialog has a frame")
        .rect
}

#[test]
fn a_dialog_that_fits_stays_as_declared_and_centred() {
    let rect = dialog_frame(Size {
        width: 800,
        height: 1000,
    });
    assert_eq!(
        rect,
        Rect {
            x: 80,
            y: 50,
            width: 640,
            height: 900
        }
    );
}

#[test]
fn a_dialog_taller_and_wider_than_the_viewport_is_clamped_to_it() {
    let rect = dialog_frame(Size {
        width: 500,
        height: 400,
    });
    assert_eq!(
        rect,
        Rect {
            x: 0,
            y: 0,
            width: 500,
            height: 400
        }
    );
}

#[test]
fn a_dialog_taller_than_the_viewport_keeps_its_width_and_takes_its_height() {
    let rect = dialog_frame(Size {
        width: 800,
        height: 400,
    });
    assert_eq!(
        rect,
        Rect {
            x: 80,
            y: 0,
            width: 640,
            height: 400
        }
    );
}

#[test]
fn the_size_a_library_opens_a_dialog_with_never_passes_the_area() {
    let layout = window_with_dialog().root().children[0].layout;
    let size = |width, height| dialog_size_within(&layout, &table(), Some(Size { width, height }));
    assert_eq!(
        size(800, 1000),
        Size {
            width: 640,
            height: 900
        }
    );
    assert_eq!(
        size(500, 1000),
        Size {
            width: 500,
            height: 900
        }
    );
    assert_eq!(
        size(800, 400),
        Size {
            width: 640,
            height: 400
        }
    );
    assert_eq!(
        size(500, 400),
        Size {
            width: 500,
            height: 400
        }
    );
    // A dialog that declares no height takes its content's: the area does not invent one.
    let content = LayoutSpec::of(NodeKind::Dialog);
    assert_eq!(
        dialog_size_within(
            &content,
            &table(),
            Some(Size {
                width: 500,
                height: 400
            })
        ),
        Size {
            width: 0,
            height: 0
        }
    );
}

#[test]
fn content_sized_dialog_is_clamped_to_the_available_area() {
    let layout = LayoutSpec::of(NodeKind::Dialog);
    let size = tessera_ui::toolkit::layout::dialog_content_size_within(
        &layout,
        &table(),
        Size {
            width: 600,
            height: 900,
        },
        Some(Size {
            width: 500,
            height: 400,
        }),
    );
    assert_eq!(
        size,
        Size {
            width: 500,
            height: 400
        }
    );
}

#[test]
fn a_scrolling_dialog_takes_its_content_from_its_least_height_up_to_the_area() {
    let layout = LayoutSpec {
        min_height: Some(Measure::FormDialogMinHeight),
        scrolls: true,
        ..LayoutSpec::of(NodeKind::Dialog)
    };
    let height = tessera_ui::toolkit::layout::dialog_size(&layout, &table()).height;
    let area = Size {
        width: 2000,
        height: height * 2,
    };
    for (content, expected) in [
        (height / 2, height),
        (height * 3 / 2, height * 3 / 2),
        (height * 3, height * 2),
    ] {
        let size = tessera_ui::toolkit::layout::dialog_content_size_within(
            &layout,
            &table(),
            Size {
                width: 600,
                height: content,
            },
            Some(area),
        );
        assert_eq!(size.height, expected, "content {content}");
    }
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

fn node(key: &'static str, kind: NodeKind) -> TreeNode {
    TreeNode::new(root().child(key), kind)
}

/// The drawn values with a margin no default has, so a read of the default shows.
fn drawn() -> DrawnValues {
    let mut drawn = DrawnValues::DEFAULT;
    drawn.card.margin = 13;
    drawn.banner.margin = 5;
    drawn
}

#[test]
fn a_resolved_card_carries_its_margin() {
    assert_eq!(resolved(&node("card", NodeKind::Card), drawn()).margin, 13);
    assert_eq!(
        resolved(&node("banner", NodeKind::Banner), drawn()).margin,
        5
    );
    assert_eq!(
        resolved(&node("button", NodeKind::Button), drawn()).margin,
        0
    );
}

#[test]
fn a_titled_row_declares_that_its_parts_trail_and_a_row_with_no_title_does_not() {
    let titled = node("row", NodeKind::ListRow)
        .with_text(TextRef::new(tessera_i18n::ids::UI_NAV_SEARCH_LABEL));
    assert!(resolved(&titled, drawn()).layout.trail);
    assert!(
        !resolved(&node("bare", NodeKind::ListRow), drawn())
            .layout
            .trail
    );
    assert!(
        !resolved(&node("note", NodeKind::Note), drawn())
            .layout
            .trail
    );
}

/// An Areas board of `cards` cards; each holds a layout selector unless `monitors`.
fn board(cards: usize, monitors: bool) -> TreeNode {
    let board = root().child("board");
    TreeNode::new(board.clone(), NodeKind::AreaBoard).with_children((0..cards).map(|index| {
        let card = board.keyed("card", index.to_string());
        let card_node = TreeNode::new(card.clone(), NodeKind::Card)
            .with_child(TreeNode::new(card.child("title"), NodeKind::Info));
        if monitors {
            card_node
        } else {
            card_node.with_child(TreeNode::new(card.child("layout"), NodeKind::Choice))
        }
    }))
}

fn page(width: u32, compact: bool) -> Viewport {
    Viewport {
        size: Size { width, height: 0 },
        compact,
    }
}

#[test]
fn the_board_uses_the_same_width_rule_with_or_without_selectors() {
    for (width, compact) in [(700, false), (530, false), (400, false), (700, true)] {
        for monitors in [false, true] {
            assert_eq!(
                board_layout_of(&board(6, monitors), page(width, compact)),
                board_layout(page(width, compact), 6)
            );
        }
    }
    assert_eq!(
        board_layout_of(&board(6, false), page(400, true)).columns,
        2
    );
}

#[test]
fn the_core_says_how_a_row_places_its_title_at_each_width() {
    let row = LayoutSpec::of(NodeKind::ListRow);
    let wide = |layout: &LayoutSpec, under: Option<u32>, width: u32| {
        row_form(Axis::Horizontal, layout, under, width)
    };
    assert_eq!(wide(&row, None, 400), RowForm::Trailing);
    assert_eq!(wide(&row, Some(300), 300), RowForm::Trailing);
    assert_eq!(wide(&row, Some(300), 299), RowForm::Stacked);
    assert_eq!(row_form(Axis::Vertical, &row, None, 400), RowForm::Stacked);
    let bare = LayoutSpec {
        trail: false,
        ..row
    };
    assert_eq!(wide(&bare, None, 400), RowForm::Leading);
    let columns = Columns {
        least: 10,
        title: 1,
        part: 1,
    };
    let tabled = LayoutSpec {
        columns: Some(columns),
        ..row
    };
    assert_eq!(wide(&tabled, None, 400), RowForm::Columns(columns));
    assert_eq!(wide(&tabled, Some(500), 400), RowForm::Stacked);
}
