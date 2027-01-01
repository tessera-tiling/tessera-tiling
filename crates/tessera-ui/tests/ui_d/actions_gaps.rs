// SPDX-License-Identifier: GPL-3.0-or-later
//! Action rows keep their inline gap when they fit and their block gap after a break.

use rstest::rstest;
use tessera_ui::toolkit::component::{Look, NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Align, Axis, Compact, Direction, FlowCard, FlowCards, LayoutSpec, Rect, Size, Viewport,
    container_form, flow_frames, solve,
};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui_test_support::{assert_eq, test_support::FlatTable};

fn placed(
    drawn: &DrawnValues,
    width: u32,
    wrap: bool,
    compact: bool,
    line_gap: Option<Spacing>,
) -> [Rect; 2] {
    let id = NodeId::root(Surface::Preferences).child("actions");
    let actions = TreeNode::new(id.clone(), NodeKind::Group)
        .with_look(Look::Actions)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Start,
            compact: Compact::Keep,
            gap: Some(Spacing::Tight),
            line_gap,
            wrap,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(
            ["first", "second"].map(|name| TreeNode::new(id.child(name), NodeKind::Info)),
        );
    let window = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Window)
        .with_layout(LayoutSpec {
            pad: None,
            gap: None,
            ..LayoutSpec::of(NodeKind::Window)
        })
        .with_child(actions);
    let frames = solve(
        &Tree::of(window),
        &FlatTable::new(907, 32, 20, 80),
        Viewport {
            size: Size {
                width,
                height: 4000,
            },
            compact,
        },
        Direction::Ltr,
        drawn,
        |_, limit| Size {
            width: 20.min(limit),
            height: 20,
        },
    );
    ["first", "second"].map(|name| {
        frames
            .iter()
            .find(|frame| frame.id == id.child(name))
            .expect("each action part has a frame")
            .rect
    })
}

#[rstest]
#[case::below(45, true, true)]
#[case::exact(46, true, false)]
#[case::above(47, true, false)]
#[case::without_wrap(45, false, false)]
fn actions_use_six_inline_and_four_between_lines(
    #[case] width: u32,
    #[case] wrap: bool,
    #[case] broken: bool,
    #[values(false, true)] compact: bool,
) {
    let [first, second] = placed(&DrawnValues::DEFAULT, width, wrap, compact, None);
    if broken {
        assert_eq!(second.x, first.x);
        assert_eq!(second.y - first.y - first.height, 4);
    } else {
        assert_eq!(second.y, first.y);
        assert_eq!(second.x - first.x - first.width, 6);
    }
}

#[rstest]
#[case::below(112, true)]
#[case::exact(113, false)]
#[case::above(114, false)]
fn actions_follow_both_changed_design_values(#[case] width: u32, #[case] broken: bool) {
    let mut drawn = DrawnValues::DEFAULT;
    drawn.layouts.actions_gap_inline = 73;
    drawn.layouts.actions_gap_block = 41;
    let [first, second] = placed(&drawn, width, true, false, None);
    if broken {
        assert_eq!(second.x, first.x);
        assert_eq!(second.y - first.y - first.height, 41);
    } else {
        assert_eq!(second.y, first.y);
        assert_eq!(second.x - first.x - first.width, 73);
    }
}

#[test]
fn an_explicit_line_gap_still_overrides_the_actions_block_gap() {
    let [first, second] = placed(&DrawnValues::DEFAULT, 40, true, false, Some(Spacing::Tight));
    assert_eq!(second.x, first.x);
    assert_eq!(second.y - first.y - first.height, 907);
}

#[rstest]
#[case::horizontal(Axis::Horizontal, 6, 4, 6, 4)]
#[case::vertical(Axis::Vertical, 6, 4, 4, 6)]
#[case::changed(Axis::Horizontal, 73, 41, 73, 41)]
#[case::changed_vertical(Axis::Vertical, 73, 41, 41, 73)]
#[case::zero(Axis::Horizontal, 0, 0, 0, 0)]
fn the_container_projects_the_physical_action_gaps(
    #[case] axis: Axis,
    #[case] inline: u32,
    #[case] block: u32,
    #[case] main: u32,
    #[case] line: u32,
) {
    let mut drawn = DrawnValues::DEFAULT;
    drawn.layouts.actions_gap_inline = inline;
    drawn.layouts.actions_gap_block = block;
    let hint = container_form(
        &LayoutSpec {
            axis,
            gap: Some(Spacing::Tight),
            ..LayoutSpec::of(NodeKind::Group)
        },
        Look::Actions,
        false,
        &drawn,
    );
    let table = FlatTable::new(907, 32, 20, 80);
    assert_eq!(
        (hint.resolved_gap(&table), hint.resolved_line_gap(&table)),
        (main, line)
    );
}

#[rstest]
#[case::below(45, true)]
#[case::exact(46, false)]
#[case::above(47, false)]
fn public_flow_frames_keep_the_two_action_gaps(#[case] width: u32, #[case] broken: bool) {
    let drawn = DrawnValues::DEFAULT;
    let hint = container_form(
        &LayoutSpec {
            axis: Axis::Horizontal,
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        },
        Look::Actions,
        false,
        &drawn,
    );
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
        &FlatTable::new(907, 32, 20, 80),
        &drawn,
        width,
        |_, limit| Size {
            width: 20.min(limit),
            height: 20,
        },
    );
    let [first, second] = [frames[0], frames[1]];
    if broken {
        assert_eq!(second.x, first.x);
        assert_eq!(second.y - first.y - first.height, 4);
    } else {
        assert_eq!(second.y, first.y);
        assert_eq!(second.x - first.x - first.width, 6);
    }
}
