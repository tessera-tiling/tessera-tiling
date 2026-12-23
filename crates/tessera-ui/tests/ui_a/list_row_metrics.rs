// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared list-row metrics: one set of numbers, read by the solver, not by a table override.

use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Compact, Direction, Inset, Size, SizeRule, TranslationTable, Viewport, container_hints, solve,
};
use tessera_ui::toolkit::names::{ControlSize, Spacing, Text};
use tessera_ui_test_support::test_support::FlatTable;

fn table() -> FlatTable {
    FlatTable::new(0, 32, 0, 0)
        .with_spacing(Spacing::RowPadH, 49)
        .with_spacing(Spacing::RowPadV, 50)
}

#[test]
fn list_row_metrics_are_the_shared_numbers() {
    let row = DrawnValues::list_row();
    assert_eq!(
        (row.padding.block, row.padding.inline),
        (
            DesignValues::LIST_ROW_PAD_BLOCK,
            DesignValues::LIST_ROW_PAD_INLINE
        )
    );
    assert_eq!(row.padding.block, 10);
    assert_eq!(row.padding.inline, 12);
    assert_eq!(row.note_height, 17);
    assert_eq!(row.radio_option_height, 36);
    // 35.81 logical pixels, kept as a whole pixel within one.
    assert!((row.radio_option_height * 100).abs_diff(3581) <= 100);
    assert_eq!(
        row.radio_option_gap,
        DesignValues::spacing(Spacing::OptionColumn)
    );
    assert_eq!(row.radio_option_gap, 8);
}

#[test]
fn the_solver_pads_a_list_row_from_the_shared_metrics() {
    let window = NodeId::root(Surface::Preferences).child("window");
    let row = window.child("row");
    let part = row.child("part");
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window).with_child(
            TreeNode::new(row.clone(), NodeKind::ListRow).with_child(
                TreeNode::new(part.clone(), NodeKind::Info)
                    .with_text(tessera_ui_test_support::adapters::unchecked_text("part")),
            ),
        ),
    )
    .expect("ids nest");
    let frames = solve(
        &tree,
        &table(),
        Viewport {
            size: Size {
                width: 430,
                height: 300,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 100.min(limit),
            height: DrawnValues::list_row().note_height,
        },
    );
    let row_frame = frames.iter().find(|frame| frame.id == row).expect("row");
    let part_frame = frames.iter().find(|frame| frame.id == part).expect("part");
    let pad = DrawnValues::list_row().padding;
    assert_eq!(part_frame.rect.x - row_frame.rect.x, pad.inline);
    assert_eq!(part_frame.rect.y - row_frame.rect.y, pad.block);
    assert_eq!(part_frame.rect.height, DrawnValues::list_row().note_height);
    assert_ne!(pad.inline, table().spacing(Spacing::RowPadH));
    assert_ne!(pad.block, table().spacing(Spacing::RowPadV));

    let hint = container_hints(
        tree.get(&row).expect("row node"),
        false,
        &DrawnValues::DEFAULT,
    );
    assert_eq!(
        hint.pad,
        Some(Inset::Drawn {
            inline: pad.inline,
            block: pad.block,
            top: 0,
        })
    );
}

/// The prototype line heights of a list row: the title line and one note line, as the browser
/// measured them in the macOS prototype at 430 px. The row pads and the row-description gap are the
/// shared numbers; with these lines they compose to the measured row heights.
const TITLE_LINE: u32 = 19; // 18.84 in the prototype
const NOTE_LINE: u32 = 17; // DrawnValues::list_row().note_height

/// A table whose body line is the measured title line; every other name is the shared number.
fn measured_table() -> FlatTable {
    FlatTable::new(0, 32, TITLE_LINE, 32)
        .with_text(Text::Caption, NOTE_LINE)
        .with_spacing(Spacing::RowPadH, 49)
        .with_spacing(Spacing::RowPadV, 50)
}

/// A titled row laid out as the prototype draws it: its title line over its note, both beside
/// the trailing control. The measure returns the measured line heights (the browser's, not the
/// library's) so the test reads the shared pads and gap, not a font.
fn measure_lines(node: &TreeNode, limit: u32) -> Size {
    let height = match node.kind {
        NodeKind::Note => NOTE_LINE,
        // The title run `title_height` measures: its line between the row's block pads.
        NodeKind::ListRow => TITLE_LINE + 2 * DrawnValues::list_row().padding.block,
        NodeKind::Number => 45,
        _ => 20,
    };
    Size {
        width: 60.min(limit),
        height,
    }
}

/// A described list row is 58.8 px tall: the block pads (10 + 10) around the title line and
/// the note line, with the row-description gap between them. That is the macOS prototype
/// `row:general.focus-follows-mouse` at 430 px, 58.81 px, kept whole within one pixel.
#[test]
fn a_described_row_is_the_measured_row_height() {
    let window = NodeId::root(Surface::Preferences).child("window");
    let row = window.child("row");
    let (description, control) = (row.child("description"), row.child("control"));
    let mut sw = TreeNode::new(control.clone(), NodeKind::Switch);
    sw.layout.size = SizeRule::Control(ControlSize::Regular);
    let mut row_node = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_text(tessera_ui_test_support::adapters::unchecked_text(
            "Focus window under pointer",
        ))
        .with_child(TreeNode::new(description, NodeKind::Note))
        .with_child(sw);
    row_node.layout.compact = Compact::Keep;
    row_node.layout.trail = true;
    let tree =
        Tree::new(TreeNode::new(window, NodeKind::Window).with_child(row_node)).expect("ids nest");
    let frames = solve(
        &tree,
        &measured_table().with_spacing(Spacing::RowDescription, 2),
        Viewport {
            size: Size {
                width: 430,
                height: 300,
            },
            compact: true,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure_lines,
    );
    let row_frame = frames.iter().find(|frame| frame.id == row).expect("row");
    assert!(
        (row_frame.rect.height as i64 - 59).abs() <= 1,
        "a described row is 58.8 px, got {}",
        row_frame.rect.height
    );
}

/// A stacked number row (HUD duration) is 100.8 px tall at 430 px wide: the block pads, the
/// title line, the note line and the stacked number control (its slider over its box). That is
/// the macOS prototype `row:application.hud-duration` at 430 px, 100.81 px, kept whole within one pixel.
#[test]
fn the_hud_duration_row_stacked_is_the_measured_row_height() {
    let window = NodeId::root(Surface::Preferences).child("window");
    let row = window.child("row");
    let (description, number) = (row.child("description"), row.child("number"));
    let mut knob = TreeNode::new(number, NodeKind::Number);
    knob.layout.wrap = true;
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window).with_child(
            TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_text(tessera_ui_test_support::adapters::unchecked_text(
                    "Display duration",
                ))
                .with_child(TreeNode::new(description, NodeKind::Note))
                .with_child(knob),
        ),
    )
    .expect("ids nest");
    let frames = solve(
        &tree,
        &measured_table(),
        Viewport {
            size: Size {
                width: 430,
                height: 300,
            },
            compact: true,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure_lines,
    );
    let row_frame = frames.iter().find(|frame| frame.id == row).expect("row");
    assert!(
        (row_frame.rect.height as i64 - 101).abs() <= 1,
        "the stacked HUD-duration row is 100.8 px, got {}",
        row_frame.rect.height
    );
}
