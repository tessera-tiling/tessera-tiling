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
    (LayoutId::FourColumnLeft, 8, 1, (1000, 0, 500, 800)),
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
