// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn flow_lines_break_where_the_next_child_no_longer_fits() {
    assert_eq!(
        flow_lines(&[40, 40, 40], 100, |_| 10, |_| false),
        [0..2, 2..3]
    );
    // The line is exactly full at 90: a child that fits to the last pixel stays on it.
    assert_eq!(
        flow_lines(&[40, 40, 40], 90, |_| 10, |_| false),
        [0..2, 2..3]
    );
    assert_eq!(
        flow_lines(&[40, 40, 40], 89, |_| 10, |_| false),
        [0..1, 1..2, 2..3]
    );
}

#[test]
fn flow_lines_use_the_lead_of_the_child_that_would_join_the_line() {
    let lead = |index| if index == 1 { 30 } else { 5 };
    assert_eq!(
        flow_lines(&[40, 40, 10], 100, lead, |_| false),
        [0..1, 1..3]
    );
}

#[test]
fn flow_lines_take_a_child_that_keeps_with_the_previous_one_to_the_next_line() {
    // The third child does not fit; the second, which it keeps with, goes down with it.
    let joined = |index| index == 2;
    assert_eq!(flow_lines(&[40, 40, 40], 100, |_| 10, joined), [0..1, 1..3]);
    // Nothing before the pair to leave behind: it stays on the line, past the room.
    let pair = flow_lines(&[60, 60], 100, |_| 10, |index| index == 1);
    assert_eq!(pair.len(), 1);
    assert_eq!(pair[0], 0..2);
}

/// Red when a part that fills its wrapping row parts a run it keeps together, instead of the row
/// moving what follows to the next line.
#[test]
fn a_kept_run_moves_the_next_part_of_the_row_to_another_line() {
    let row_id = NodeId::root(Surface::Preferences);
    let keys_id = row_id.child("keys");
    let key = |name: &'static str, joined: bool| {
        let mut key = TreeNode::new(keys_id.child(name), NodeKind::Info);
        key.layout.keeps_with_previous = joined;
        key.layout.can_break_before = joined;
        key
    };
    let wrapping = LayoutSpec {
        axis: Axis::Horizontal,
        wrap: true,
        gap: None,
        size: SizeRule::Fill,
        ..LayoutSpec::of(NodeKind::Group)
    };
    let keys = TreeNode::new(keys_id.clone(), NodeKind::Group)
        .with_layout(wrapping)
        .with_child(key("first", false))
        .with_child(key("second", true));
    let link = TreeNode::new(row_id.child("link"), NodeKind::Info);
    let row = TreeNode::new(row_id.clone(), NodeKind::Group)
        .with_layout(wrapping)
        .with_child(keys)
        .with_child(link);
    // Two parts fit in the 200 of the window, three do not.
    let frames = solve_measured(row, |_, _| Size {
        width: 80,
        height: 20,
    });
    let first = rect(&frames, &keys_id.child("first"));
    let second = rect(&frames, &keys_id.child("second"));
    let link = rect(&frames, &row_id.child("link"));
    assert_eq!(first.y, second.y, "the run stands on one line");
    assert!(link.y >= first.y + first.height, "{link:?} under {first:?}");
}

#[test]
fn flow_break_points_need_an_oversized_run_and_a_declared_start() {
    let widths = [30, 10, 30, 10, 30];
    let joined = |index| index > 0;
    let can_break_before = |index| index == 2 || index == 4;
    assert_eq!(
        flow_break_points(&widths, 80, |_| 0, joined, can_break_before),
        [2, 4]
    );
    assert_eq!(
        flow_break_points(
            &widths[..3],
            70,
            |_| 0,
            |index| index > 0,
            |index| index == 2
        ),
        Vec::<usize>::new()
    );
}

#[test]
fn flow_lines_keep_fit_groups_whole_and_break_oversized_groups_at_declared_starts() {
    let fits = flow_lines_with_breaks(
        &[20, 30, 10, 30],
        70,
        |_| 0,
        |index| index > 1,
        |index| index == 3,
    );
    assert_eq!(fits, [0..1, 1..4]);

    let oversized = flow_lines_with_breaks(
        &[10, 20, 10, 20, 10, 20],
        70,
        |_| 0,
        |index| index > 1,
        |index| index == 3 || index == 5,
    );
    assert_eq!(oversized, [0..1, 1..5, 5..6]);
}

#[test]
fn the_reorder_chord_crosses_the_line_as_one_at_the_fit_boundary() {
    let drawn = DrawnValues::DEFAULT;
    let hint = container_form(
        &LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            wrap: true,
            gap: None,
            ..LayoutSpec::of(NodeKind::Group)
        },
        Look::Plain,
        false,
        &drawn,
    );
    let mut cards = [FlowCard {
        kind: NodeKind::Info,
        layout: LayoutSpec::of(NodeKind::Info),
    }; 7];
    cards[1].layout.inline_run = true;
    let spec = FlowCards {
        hint,
        cards: &cards,
        margin: 0,
        grid: None,
    };
    let frames = |width| {
        flow_frames_with_chord(
            spec,
            &Table,
            &drawn,
            width,
            |index, _| Size {
                width: [70, 24, 14, 24, 26, 24, 150][index],
                height: 20,
            },
            |_, _| None,
        )
    };
    let positions = |frames: Vec<Rect>| [1, 2, 3].map(|at| (frames[at].x, frames[at].y));
    assert_eq!(positions(frames(132)), [(70, 0), (94, 0), (108, 0)]);
    assert_eq!(positions(frames(131)), [(0, 20), (24, 20), (38, 20)]);
}
