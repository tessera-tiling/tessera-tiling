// SPDX-License-Identifier: GPL-3.0-or-later
//! A container's resolved gap controls both its measured flow and its native hint.

use rstest::rstest;
use tessera_ui::toolkit::component::{Look, NodeKind, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, FlowCard, FlowCards, LayoutSpec, Size, container_hints, flow_frames,
};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui_test_support::{assert_eq, test_support::FlatTable};

#[rstest]
#[case::absent(Look::Plain, Axis::Horizontal, None, 0)]
#[case::named(Look::Plain, Axis::Horizontal, Some(Spacing::Tight), 907)]
#[case::drawn(Look::MatrixRow, Axis::Horizontal, Some(Spacing::Tight), 731)]
#[case::drawn_zero(Look::Knobs, Axis::Vertical, Some(Spacing::Tight), 0)]
#[case::horizontal_banner(Look::StatusBanner, Axis::Horizontal, Some(Spacing::Tight), 713)]
#[case::vertical_banner(Look::StatusBanner, Axis::Vertical, Some(Spacing::Tight), 907)]
fn the_resolved_gap_places_the_parts_of_a_flow(
    #[case] look: Look,
    #[case] axis: Axis,
    #[case] gap: Option<Spacing>,
    #[case] expected: u32,
) {
    let table = FlatTable::new(907, 32, 20, 80);
    let mut drawn = DrawnValues::DEFAULT;
    drawn.layouts.matrix_column_gap = 731;
    drawn.layouts.knobs_gap = 0;
    drawn.banner_icon_gap = 713;
    let row = TreeNode::new(
        NodeId::root(Surface::Preferences).child("gap"),
        NodeKind::Group,
    )
    .with_look(look)
    .with_layout(LayoutSpec {
        axis,
        gap,
        wrap: true,
        ..LayoutSpec::of(NodeKind::Group)
    });
    let hint = container_hints(&row, false, &drawn);
    assert_eq!(hint.resolved_gap(&table), expected);
    let frames = flow_frames(
        FlowCards {
            hint,
            cards: &[FlowCard {
                kind: NodeKind::Info,
                layout: LayoutSpec::of(NodeKind::Info),
            }; 2],
            margin: 0,
            grid: None,
        },
        &table,
        &drawn,
        4000,
        |_, _| Size {
            width: 20,
            height: 20,
        },
    );
    let actual = match axis {
        Axis::Horizontal => frames[1].x - frames[0].x - frames[0].width,
        Axis::Vertical => frames[1].y - frames[0].y - frames[0].height,
    };
    assert_eq!(actual, expected);
}
