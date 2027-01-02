// SPDX-License-Identifier: GPL-3.0-or-later
//! The segments of a permission level: none under the least of the core, and in the compact form
//! equal parts of the line their group spans.

use tessera_ui::toolkit::layout::{segment_widths, segments_share_line};

use super::*;

const GAP: i32 = 2;

fn levels_layout() -> LayoutSpec {
    LayoutSpec {
        axis: Axis::Horizontal,
        wrap: true,
        span_compact: Span::Full,
        ..spec(NodeKind::Group)
    }
}

/// A row of a page: its copy, then a strip of three chips drawn in `look`.
fn strip_row(look: Look) -> (Tree, NodeId) {
    let row = surface_root().child("row");
    let strip = row.child("level");
    let chips = ["a", "b", "c"].map(|key| {
        TreeNode::new(strip.keyed("level", key), NodeKind::Chip).with_layout(LayoutSpec {
            size: SizeRule::AtLeast(Measure::LevelMinWidth),
            ..spec(NodeKind::Chip)
        })
    });
    let list = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_layout(spec(NodeKind::ListRow))
        .with_text(tessera_ui_test_support::adapters::unchecked_text("title"))
        .with_child(
            TreeNode::new(strip.clone(), NodeKind::Group)
                .with_look(look)
                .with_layout(levels_layout())
                .with_children(chips),
        );
    let root = TreeNode::new(surface_root(), NodeKind::Window).with_child(list);
    (Tree::new(root).expect("ids nest"), strip)
}

/// The strip's width and the widths of its segments, each segment `own` wide by itself.
fn widths(look: Look, own: u32, viewport: Viewport) -> (u32, Vec<u32>) {
    let (tree, strip) = strip_row(look);
    let frames = solve(
        &tree,
        &TestTable::new(),
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| match node.kind {
            NodeKind::Chip => size(own.min(limit), 28),
            _ => size(60.min(limit), 20),
        },
    );
    let parts = ["a", "b", "c"]
        .map(|key| frame_of(&frames, &strip.keyed("level", key)).width)
        .to_vec();
    (frame_of(&frames, &strip).width, parts)
}

#[rstest::rstest]
#[case::a_short_text_takes_the_least(43, 73)]
#[case::a_long_text_takes_what_it_needs(90, 90)]
fn a_wide_segment_is_never_under_the_least(#[case] own: u32, #[case] expected: u32) {
    let (_, parts) = widths(Look::Levels, own, viewport(1000, 600, false));
    assert_eq!(parts, vec![expected; 3]);
}

#[test]
fn the_compact_segments_share_the_whole_line_equally() {
    let room = 430 - 2 * DrawnValues::list_row().padding.inline;
    let (strip, parts) = widths(Look::Levels, 43, viewport(430, 600, true));
    assert_eq!(strip, room);
    let gap = DrawnValues::DEFAULT
        .look_box(Look::Levels)
        .and_then(|boxed| boxed.gap)
        .unwrap_or_else(|| {
            spec(NodeKind::Group)
                .gap
                .map_or(0, |name| TestTable::new().spacing(name))
        });
    assert_eq!(parts.iter().sum::<u32>() + 2 * gap, room);
    assert!(parts.iter().max().unwrap() - parts.iter().min().unwrap() <= 2);
}

#[test]
fn a_plain_segmented_strip_keeps_its_own_width_in_the_compact_form() {
    let (_, parts) = widths(Look::Segmented, 90, viewport(430, 600, true));
    assert_eq!(parts, vec![90; 3]);
}

#[rstest::rstest]
#[case::levels_compact(Look::Levels, true, true)]
#[case::levels_wide(Look::Levels, false, false)]
#[case::other_strip(Look::Segmented, true, false)]
fn only_the_compact_levels_share_their_line(
    #[case] look: Look,
    #[case] compact: bool,
    #[case] shares: bool,
) {
    assert_eq!(segments_share_line(&levels_layout(), look, compact), shares);
}

#[rstest::rstest]
#[case::equal(&[72, 80, 72], 373, &[123, 123, 123])]
#[case::the_last_takes_the_spare_pixels(&[72, 72, 72], 375, &[123, 123, 125])]
#[case::no_text_is_cut(&[72, 200, 72], 373, &[84, 200, 85])]
#[case::no_room_to_share(&[100, 100, 100], 200, &[100, 100, 100])]
fn the_shares_fill_the_line_and_cut_no_text(
    #[case] own: &[i32],
    #[case] room: i32,
    #[case] expected: &[i32],
) {
    assert_eq!(segment_widths(own, room, GAP), expected);
}
