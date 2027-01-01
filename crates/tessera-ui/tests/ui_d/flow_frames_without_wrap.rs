// SPDX-License-Identifier: GPL-3.0-or-later
//! An unbounded flow does not advance a cross cursor after its last line.

use rstest::rstest;
use tessera_ui::toolkit::component::{Look, NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Align, Axis, ContainerHint, Direction, FlowCard, FlowCards, LayoutSpec, Rect, Size, Viewport,
    container_form, flow_frames, flow_frames_with_chord, flow_frames_with_last_lines, solve,
};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui_test_support::{assert_eq, test_support::FlatTable};

#[derive(Clone, Copy)]
enum Api {
    Plain,
    LastLines,
    Chord,
}

fn hint(wrap: bool) -> ContainerHint {
    container_form(
        &LayoutSpec {
            axis: Axis::Horizontal,
            pad: None,
            gap: Some(Spacing::Tight),
            wrap,
            ..LayoutSpec::of(NodeKind::Group)
        },
        Look::Plain,
        false,
        &DrawnValues::DEFAULT,
    )
}

fn placed(count: usize, form: ContainerHint, width: u32, api: Api) -> Vec<Rect> {
    let cards = vec![
        FlowCard {
            kind: NodeKind::Info,
            layout: LayoutSpec::of(NodeKind::Info)
        };
        count
    ];
    let spec = FlowCards {
        hint: form,
        cards: &cards,
        margin: 0,
        grid: None,
    };
    let table = FlatTable::new(907, 32, 20, 80);
    let drawn = DrawnValues::DEFAULT;
    let measure = |_, _| Size {
        width: 20,
        height: 20,
    };
    match api {
        Api::Plain => flow_frames(spec, &table, &drawn, width, measure),
        Api::LastLines => {
            flow_frames_with_last_lines(spec, &table, &drawn, width, measure, |_, _| None)
        }
        Api::Chord => flow_frames_with_chord(spec, &table, &drawn, width, measure, |_, _| None),
    }
}

#[test]
fn the_original_nonwrapping_reproduction_returns_frames_without_overflow() {
    let form = hint(false);
    assert!(!form.wrap);
    assert_eq!(form.align, Align::Stretch);
    assert_eq!(
        placed(2, form, 4000, Api::Plain),
        vec![
            Rect {
                x: 0,
                y: 0,
                width: 20,
                height: u32::MAX
            },
            Rect {
                x: 927,
                y: 0,
                width: 20,
                height: u32::MAX
            },
        ]
    );
}

#[rstest]
#[case::empty_without_wrap(0, false, 4000, &[])]
#[case::empty_with_wrap(0, true, 4000, &[])]
#[case::single_without_wrap(1, false, 4000, &[(0, 0, 20)])]
#[case::without_wrap_when_parts_do_not_fit(2, false, 40, &[(0, 0, 0), (40, 0, 0)])]
#[case::one_wrapped_line(2, true, 4000, &[(0, 0, 20), (927, 0, 20)])]
#[case::below_wrapped_fit(3, true, 946, &[(0, 0, 20), (0, 927, 20), (0, 1854, 20)])]
#[case::exact_wrapped_fit(3, true, 947, &[(0, 0, 20), (927, 0, 20), (0, 927, 20)])]
#[case::above_wrapped_fit(3, true, 948, &[(0, 0, 20), (927, 0, 20), (0, 927, 20)])]
fn the_public_wrappers_preserve_line_geometry(
    #[case] count: usize,
    #[case] wrap: bool,
    #[case] width: u32,
    #[case] expected: &[(u32, u32, u32)],
    #[values(Api::Plain, Api::LastLines, Api::Chord)] api: Api,
) {
    let expected: Vec<_> = expected
        .iter()
        .map(|&(x, y, width)| Rect {
            x,
            y,
            width,
            height: 20,
        })
        .collect();
    let mut form = hint(wrap);
    form.align = Align::Start;
    assert_eq!(placed(count, form, width, api), expected);
}

#[test]
fn a_nonwrapping_kept_chord_stays_on_its_line() {
    let mut cards = [FlowCard {
        kind: NodeKind::Info,
        layout: LayoutSpec::of(NodeKind::Info),
    }; 7];
    cards[1].layout.inline_run = true;
    let mut form = hint(false);
    form.align = Align::Start;
    let frames = flow_frames_with_chord(
        FlowCards {
            hint: form,
            cards: &cards,
            margin: 0,
            grid: None,
        },
        &FlatTable::new(907, 32, 20, 80),
        &DrawnValues::DEFAULT,
        4000,
        |_, _| Size {
            width: 20,
            height: 20,
        },
        |_, _| None,
    );
    let expected: Vec<_> = [0, 927, 947, 967, 1894, 2821, 3748]
        .map(|x| Rect {
            x,
            y: 0,
            width: 20,
            height: 20,
        })
        .into();
    assert_eq!(frames, expected);
}

#[rstest]
#[case::horizontal(Axis::Horizontal, 4000, 100, [(0, 40), (927, 40)])]
#[case::vertical(Axis::Vertical, 100, 4000, [(40, 0), (40, 927)])]
fn a_finite_viewport_keeps_its_centered_parts(
    #[case] axis: Axis,
    #[case] width: u32,
    #[case] height: u32,
    #[case] expected: [(u32, u32); 2],
) {
    let id = NodeId::root(Surface::Preferences).child("finite");
    let ids = [id.child("first"), id.child("second")];
    let root = TreeNode::new(id, NodeKind::Group)
        .with_layout(LayoutSpec {
            axis,
            align: Align::Center,
            gap: Some(Spacing::Tight),
            wrap: false,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(
            ids.iter()
                .map(|id| TreeNode::new(id.clone(), NodeKind::Info)),
        );
    let frames = solve(
        &Tree::of(root),
        &FlatTable::new(907, 32, 20, 80),
        Viewport {
            size: Size { width, height },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, _| Size {
            width: 20,
            height: 20,
        },
    );
    let actual = ids.map(|id| {
        frames
            .iter()
            .find(|frame| frame.id == id)
            .expect("each part has a frame")
            .rect
    });
    assert_eq!(
        actual,
        expected.map(|(x, y)| Rect {
            x,
            y,
            width: 20,
            height: 20
        })
    );
}
