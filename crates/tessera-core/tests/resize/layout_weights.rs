// SPDX-License-Identifier: GPL-3.0-or-later
//! A pointer drag on any internal edge of the four-column, grid, column and row layouts
//! moves the line weight that owns the edge, and the new weight survives every
//! later retile. With no drag the geometry is exactly the equal split the
//! layouts always had.

use crate::resize::windows::window_on;

use tessera_core::commands::{Command, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::{
    LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, WindowId, WindowMinimumSize,
    WindowTile, compute_layout_with_floors, compute_layout_with_weights, weight_slot_count,
    weights_are_usable,
};
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

const OUTPUT: OutputId = OutputId::new(0);
const WEIGHTED: [LayoutId; 5] = [
    LayoutId::FourColumnLeft,
    LayoutId::FourColumnRight,
    LayoutId::Grid,
    LayoutId::Column,
    LayoutId::Row,
];

use crate::resize::rects::rect;

fn small_window(id: u64) -> Window {
    let mut w = window_on(id, OUTPUT, WorkspaceId::new(0));
    w.observed.client = Rect::new(0, 0, 100, 100);
    w
}

fn state(layout: LayoutId, count: u64) -> Session {
    let mut state = Session::default();
    state.set_work_area(OUTPUT, rect(0, 0, 2000, 1000));
    state.set_output_layout(OUTPUT, layout);
    for id in 0..count {
        apply_command(&mut state, Command::AddWindow(Box::new(small_window(id)))).unwrap();
    }
    state
}

fn frames(state: &Session) -> Vec<Rect> {
    state
        .placements_for_output(OUTPUT)
        .expect("layout must compute")
        .iter()
        .map(|placement| placement.frame)
        .collect()
}

fn close_enough(frame: Rect, target: Rect) -> bool {
    frame.width().abs_diff(target.width()) <= 2 && frame.height().abs_diff(target.height()) <= 2
}

#[test]
fn equal_weights_reproduce_the_equal_split_for_every_window_count() {
    let area = rect(13, 7, 1999, 1001);
    let options = LayoutOptions::default();
    for layout in WEIGHTED {
        for count in 1..=12_u64 {
            let tiles: Vec<WindowTile> = (0..count)
                .map(|id| WindowTile {
                    window: WindowId::new(id),
                })
                .collect();
            let request = || LayoutRequest {
                width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
                width_limits: tessera_core::layout::WidthLimits::DEFAULT,
                layout,
                area,
                windows: &tiles,
                options: &options,
                frame_margins: WindowFrameMargins::default(),
                global_visible_window_count: tiles.len(),
                minimum_size: WindowMinimumSize::default(),
                smart_gaps: Default::default(),
                zoomed: false,
                ceiling_widths: &[],
                ceiling_heights: &[],
            };
            let plain = compute_layout_with_floors(request(), &[], &[]).unwrap();
            let slots = weight_slot_count(layout, tiles.len()).unwrap();
            let equal =
                compute_layout_with_weights(request(), &[], &[], &vec![500; slots]).unwrap();
            let none = compute_layout_with_weights(request(), &[], &[], &[]).unwrap();
            assert_eq!(plain, equal, "{layout:?} x{count}");
            assert_eq!(plain, none, "{layout:?} x{count}");
        }
    }
}

/// `(x, y, width, height)` of the frame the pointer left a window with.
type Frame = (i32, i32, u32, u32);

/// (layout, windows, dragged window, frame the pointer left it with).
const DRAGS: [(LayoutId, u64, u64, Frame); 11] = [
    // Four equal columns of 500: window 0 widens, then window 3 (the last
    // column, whose right edge is the screen's) shrinks from its left edge.
    (LayoutId::FourColumnLeft, 4, 0, (500, 0, 800, 1000)),
    (LayoutId::FourColumnLeft, 4, 3, (1700, 0, 300, 1000)),
    (LayoutId::FourColumnRight, 4, 2, (1300, 0, 700, 1000)),
    // Eight windows: window 1 sits in a column of three stacked panes.
    (LayoutId::FourColumnLeft, 8, 1, (1000, 0, 500, 550)),
    // A 2x2 grid: the column edge, then the row edge of one column.
    (LayoutId::Grid, 4, 0, (0, 0, 1200, 500)),
    (LayoutId::Grid, 4, 1, (0, 300, 1000, 700)),
    (LayoutId::Grid, 4, 3, (800, 600, 1200, 400)),
    // Column, main ratio 0.5 of 2000: the secondary windows 1 and 2 share
    // 1000..2000; dragging the edge between them widens window 1.
    (LayoutId::Column, 3, 1, (1000, 0, 700, 1000)),
    // Column, three windows: the border between the middle and the last
    // column dragged 80px outwards from the middle one, and 100px inwards
    // from the last one.
    (LayoutId::Column, 3, 1, (1000, 0, 580, 1000)),
    (LayoutId::Column, 3, 2, (1400, 0, 600, 1000)),
    // Row: the same edge, between the secondary rows.
    (LayoutId::Row, 3, 2, (0, 600, 2000, 400)),
];

#[test]
fn dragging_an_internal_edge_persists_after_the_retile() {
    for (layout, count, id, (x, y, width, height)) in DRAGS {
        let target = rect(x, y, width, height);
        let mut state = state(layout, count);
        let before = frames(&state);
        let index = usize::try_from(id).unwrap();

        assert!(
            state.resize_line_weights(WindowId::new(id), target),
            "{layout:?} x{count}, drag {id}: the resize must move a weight"
        );
        let after = frames(&state);
        assert_ne!(before, after, "{layout:?} x{count}/{id}");
        assert!(
            close_enough(after[index], target),
            "{layout:?} x{count}/{id}: {:?} is not {target:?}",
            after[index]
        );

        // Every retile recomputes from the state and keeps the drag.
        state.sync_bsp_trees();
        assert_eq!(frames(&state), after, "{layout:?} x{count}/{id}");
        // The frames still tile the area without overlap.
        for (i, a) in after.iter().enumerate() {
            for b in &after[i + 1..] {
                assert!(
                    a.intersection(*b).is_none(),
                    "{layout:?}: {a:?} overlaps {b:?}"
                );
            }
        }
    }
}

#[test]
fn a_drag_that_reproduces_the_current_frame_changes_nothing() {
    for layout in WEIGHTED {
        let mut state = state(layout, 4);
        let current = frames(&state)[1];
        assert!(!state.resize_line_weights(WindowId::new(1), current));
        assert!(
            state.areas.values().all(|area| area.weights.is_empty()),
            "{layout:?}"
        );
    }
}

/// A drag in live steps, then released where the last step was: the release
/// repeats the last frame and must not move the grabbed border back.
#[test]
fn the_release_of_a_drag_keeps_the_grabbed_border() {
    let mut state = state(LayoutId::Column, 3);
    let steps = [
        rect(1000, 0, 520, 1000),
        rect(1000, 0, 550, 1000),
        rect(1000, 0, 580, 1000),
    ];
    for step in steps {
        assert!(state.resize_line_weights(WindowId::new(1), step));
    }
    let before = frames(&state);
    assert!(!state.resize_line_weights(WindowId::new(1), steps[2]));
    assert_eq!(frames(&state), before);
    assert!(close_enough(before[1], steps[2]), "{:?}", before[1]);
}

/// The stored weights of `layout`, `None` when no drag left any.
fn weights(state: &Session, layout: LayoutId) -> Option<&Vec<u16>> {
    state
        .areas
        .values()
        .find_map(|area| area.weights.get(&layout))
}

/// A window that took the whole work area (a zoom) is a frame no weight gives:
/// storing the nearest one would leave its neighbours a strip.
#[test]
fn a_window_as_large_as_the_work_area_moves_no_weight() {
    let area = rect(0, 25, 1920, 1055);
    for (layout, count, id) in [
        (LayoutId::Column, 3, 1),
        (LayoutId::Row, 3, 1),
        (LayoutId::Grid, 2, 0),
        (LayoutId::Grid, 4, 3),
        (LayoutId::FourColumnLeft, 5, 0),
    ] {
        let mut state = state(layout, count);
        state.set_work_area(OUTPUT, area);
        let before = frames(&state);
        let moved = state.resize_line_weights(WindowId::new(id), area);
        assert_eq!(weights(&state, layout), None, "{layout:?} x{count}/{id}");
        assert!(!moved, "{layout:?} x{count}/{id}");
        assert_eq!(frames(&state), before, "{layout:?} x{count}/{id}");
    }
}

/// The edge between two windows of one line belongs to those two: the windows
/// of the other lines stay where they are.
#[test]
fn a_drag_inside_one_line_leaves_the_other_lines_alone() {
    // (layout, windows, dragged window, its bottom edge moves by, windows that may move)
    let cases: [(LayoutId, u64, usize, i32, &[usize]); 5] = [
        // Columns 0 1 | 2 3.
        (LayoutId::Grid, 4, 0, 120, &[0, 1]),
        (LayoutId::Grid, 4, 2, 120, &[2, 3]),
        (LayoutId::Grid, 4, 2, -120, &[2, 3]),
        // Columns 0 1 | 2 3 4 | 5 6 7.
        (LayoutId::Grid, 8, 2, 90, &[2, 3]),
        (LayoutId::Grid, 8, 5, -90, &[5, 6]),
    ];
    for (layout, count, id, delta, may_move) in cases {
        let mut state = state(layout, count);
        let before = frames(&state);
        let start = before[id];
        let target = rect(
            start.x(),
            start.y(),
            start.width(),
            start.height().saturating_add_signed(delta),
        );
        assert!(state.resize_line_weights(WindowId::new(id as u64), target));
        let after = frames(&state);
        assert!(close_enough(after[id], target), "{:?}", after[id]);
        for other in (0..before.len()).filter(|other| !may_move.contains(other)) {
            assert_eq!(
                after[other], before[other],
                "{layout:?} x{count}: a drag of {id} by {delta} moved {other}"
            );
        }
    }
}

/// Whatever the pointer does, no line ends under a fifth of an equal one, and
/// what one line gains its neighbour gives.
#[test]
fn no_sequence_of_resizes_leaves_a_strip() {
    for layout in WEIGHTED {
        for count in [3_u64, 4] {
            let mut state = state(layout, count);
            let mut moves = 0;
            for step in 0..12_u64 {
                let id = step * 7 % count;
                let before = frames(&state)[usize::try_from(id).unwrap()];
                let delta = [-90, 60, -700, 900, 140, -30][(step % 6) as usize];
                let grown = |length: u32| length.saturating_add_signed(delta).max(1);
                let target = if step % 2 == 0 {
                    rect(
                        before.x(),
                        before.y(),
                        grown(before.width()),
                        before.height(),
                    )
                } else {
                    rect(
                        before.x(),
                        before.y(),
                        before.width(),
                        grown(before.height()),
                    )
                };
                moves += u32::from(state.resize_line_weights(WindowId::new(id), target));
                let Some(weights) = weights(&state, layout) else {
                    continue;
                };
                let sum: usize = weights.iter().map(|weight| usize::from(*weight)).sum();
                assert_eq!(sum, 500 * weights.len(), "{layout:?} x{count}: {weights:?}");
                assert!(
                    weights.iter().all(|weight| *weight >= 100),
                    "{layout:?} x{count}: {weights:?}"
                );
            }
            assert!(
                moves > 1,
                "{layout:?} x{count}: {moves} drags moved a weight"
            );
        }
    }
}

/// A list an earlier version saved can hold more than an equal share per line;
/// a drag on it must follow the pointer and must not store a list the next
/// load drops or refuses.
#[test]
fn a_drag_on_a_heavier_stored_list_follows_the_pointer() {
    for list in [vec![500, 1166, 500], vec![10_000; 3]] {
        let mut state = state(LayoutId::Column, 3);
        let area = state
            .areas
            .entry((WorkspaceId::new(0), OUTPUT))
            .or_default();
        area.weights.insert(LayoutId::Column, list);
        for width in (200..=800).step_by(40) {
            let target = rect(1000, 0, width, 1000);
            assert!(state.resize_line_weights(WindowId::new(1), target));
            let frame = frames(&state)[1];
            assert!(close_enough(frame, target), "{frame:?}, not {target:?}");
            let weights = weights(&state, LayoutId::Column).unwrap();
            assert!(weights_are_usable(weights), "{width}: {weights:?}");
            assert!(
                weights.iter().all(|weight| (100..=10_000).contains(weight)),
                "{width}: {weights:?}"
            );
        }
    }
}

/// A corner drag asks for two edges: the one the layout can move follows, the
/// screen edge stays.
#[test]
fn a_corner_drag_keeps_the_edge_the_layout_can_move() {
    let mut state = state(LayoutId::Grid, 4);
    let start = frames(&state)[1];
    assert_eq!(start, rect(0, 500, 1000, 500));
    assert!(state.resize_line_weights(WindowId::new(1), rect(0, 500, 1300, 400)));
    let after = frames(&state)[1];
    assert!(after.width().abs_diff(1300) <= 2, "{after:?}");
    assert_eq!((after.y(), after.height()), (500, 500));
}

/// One unit of weight is several pixels on a very wide screen: a drag between
/// two of those steps is still a drag the layout can show.
#[test]
fn a_drag_on_a_very_wide_screen_follows_the_pointer() {
    for x in 0..12 {
        let mut state = state(LayoutId::Grid, 2);
        state.set_work_area(OUTPUT, rect(0, 0, 7680, 2000));
        let target = rect(0, 0, 4200 + x, 2000);
        assert!(state.resize_line_weights(WindowId::new(0), target), "{x}");
        let width = frames(&state)[0].width();
        assert!(
            width.abs_diff(target.width()) <= 8,
            "{width} for {target:?}"
        );
    }
}

/// Dragging the edge a main pane ratio owns (between the main and the
/// secondary group) is not a weight: the ratio recommendation takes it, and
/// no weight may fake the drag by growing the window on its other edge.
#[test]
fn an_edge_the_ratio_owns_moves_no_weight() {
    let mut state = state(LayoutId::Column, 3);
    let current = frames(&state)[1];
    let dragged_left = rect(
        current.x() - 200,
        current.y(),
        current.width() + 200,
        current.height(),
    );
    assert!(!state.resize_line_weights(WindowId::new(1), dragged_left));
    assert!(state.areas.values().all(|area| area.weights.is_empty()));
}

#[test]
fn the_outer_edge_of_the_last_column_moves_no_weight() {
    let mut state = state(LayoutId::Column, 3);
    let last = frames(&state)[2];
    let dragged_right_edge = rect(last.x(), last.y(), last.width() - 100, last.height());
    assert!(!state.resize_line_weights(WindowId::new(2), dragged_right_edge));
    assert!(state.areas.values().all(|area| area.weights.is_empty()));
}

#[test]
fn a_resize_changes_only_its_own_layout_and_window_count() {
    let mut state = state(LayoutId::Grid, 4);
    assert!(state.resize_line_weights(WindowId::new(0), rect(0, 0, 1200, 500)));
    let dragged = frames(&state);

    // Another window count starts equal again.
    apply_command(&mut state, Command::AddWindow(Box::new(small_window(9)))).unwrap();
    let five = frames(&state);
    for area in state.areas.values_mut() {
        area.weights.clear();
    }
    assert_eq!(five, frames(&state));

    // Another layout does not read the grid weights.
    let mut other = self::state(LayoutId::Grid, 4);
    other.resize_line_weights(WindowId::new(0), rect(0, 0, 1200, 500));
    other.set_output_layout(OUTPUT, LayoutId::FourColumnLeft);
    assert_eq!(
        frames(&other),
        frames(&self::state(LayoutId::FourColumnLeft, 4))
    );
    other.set_output_layout(OUTPUT, LayoutId::Grid);
    assert_eq!(frames(&other), dragged);
}

#[test]
fn layouts_without_resizable_lines_report_no_weight_resize() {
    for layout in [
        LayoutId::Maximized,
        LayoutId::Floating,
        LayoutId::Tall,
        LayoutId::Bsp,
    ] {
        let mut state = state(layout, 3);
        assert!(!state.resize_line_weights(WindowId::new(0), rect(0, 0, 700, 1000)));
        assert!(
            state.areas.values().all(|area| area.weights.is_empty()),
            "{layout:?}"
        );
    }
    assert_eq!(weight_slot_count(LayoutId::Tall, 3), None);
}

/// Pins the slot count of every layout: the four-column layouts (4 columns + cells), the
/// grid (`ceil(sqrt(n))` lines + cells) and the column and row layouts (cells) have
/// resizable lines.
#[test]
fn weight_slot_count_is_pinned_for_every_layout() {
    for layout in LayoutId::ALL {
        for (count, four_columns, grid) in [(1, 5, 2), (4, 8, 6), (5, 9, 8)] {
            let expected = match layout {
                LayoutId::FourColumnLeft | LayoutId::FourColumnRight => Some(four_columns),
                LayoutId::Grid => Some(grid),
                LayoutId::Column | LayoutId::Row => Some(count),
                _ => None,
            };
            assert_eq!(
                weight_slot_count(layout, count),
                expected,
                "{layout:?} {count}"
            );
        }
        assert_eq!(weight_slot_count(layout, 0), None, "{layout:?} 0");
    }
}
#[test]
fn a_dragged_four_column_layout_uses_a_derived_main_count_when_floors_need_room() {
    let mut state = state(LayoutId::FourColumnLeft, 4);
    assert!(state.resize_line_weights(WindowId::new(0), rect(500, 0, 800, 1000)));
    let weights = state.areas.values().next().unwrap().weights[&LayoutId::FourColumnLeft].clone();
    for id in 0..4 {
        state.record_learned_minimum(
            WindowId::new(id),
            tessera_core::overflow::LearnedMinimum {
                width: 600,
                height: 0,
            },
        );
    }

    let placements = state.placements_for_output(OUTPUT).unwrap();
    assert_eq!(placements.len(), 4);
    for placement in &placements {
        assert!(placement.frame.width() >= 600, "{placement:?}");
        assert_eq!(
            rect(0, 0, 2000, 1000).intersection(placement.frame),
            Some(placement.frame)
        );
    }
    for (index, first) in placements.iter().enumerate() {
        for second in &placements[index + 1..] {
            assert!(first.frame.intersection(second.frame).is_none());
        }
    }
    assert_eq!(state.effective(Some(OUTPUT)).options.main_pane_count, 1);
    assert_eq!(
        state.areas.values().next().unwrap().weights[&LayoutId::FourColumnLeft],
        weights
    );
}
#[test]
fn a_dragged_four_column_layout_allocates_configured_minimums_before_expansion() {
    let mut state = state(LayoutId::FourColumnLeft, 4);
    assert!(state.resize_line_weights(WindowId::new(0), rect(500, 0, 800, 1000)));
    let weights = state.areas.values().next().unwrap().weights[&LayoutId::FourColumnLeft].clone();
    state.update_policy(|policy| policy.window_minimum_size.width = 600);

    let placements = state.placements_for_output(OUTPUT).unwrap();
    assert_eq!(placements.len(), 4);
    for placement in &placements {
        assert!(placement.frame.width() >= 600, "{placement:?}");
        assert_eq!(
            rect(0, 0, 2000, 1000).intersection(placement.frame),
            Some(placement.frame)
        );
    }
    for (index, first) in placements.iter().enumerate() {
        for second in &placements[index + 1..] {
            assert!(first.frame.intersection(second.frame).is_none());
        }
    }
    assert_eq!(state.effective(Some(OUTPUT)).options.main_pane_count, 1);
    assert_eq!(
        state.areas.values().next().unwrap().weights[&LayoutId::FourColumnLeft],
        weights
    );
}
