// SPDX-License-Identifier: GPL-3.0-or-later
//! Mouse resizes feed a main-pane ratio recommendation, and the ratio is
//! recovered through the layout engine itself, so every layout that varies
//! with `main_pane_ratio` accepts the resize. Layouts without a main-pane
//! split (fullscreen, floating, four-column, grid) must report `None` and keep
//! their geometry; bsp reports `None` too and moves its own split instead
//! (`bsp_resize.rs`). A drag recommends the ratio that puts the grabbed edge
//! under the pointer; the release of a drag and a drag of an edge no ratio can
//! move leave the ratio alone.

use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, WindowFrameMargins, WindowId};
use tessera_core::model::{OutputId, Session};

use crate::resize::rects::rect;
use crate::resize::windows::window;

/// Pixel rounding the layout engine may add to any resize claim.
const ROUNDING_PX: i32 = 1;

fn set_ratio(state: &mut Session, ratio: f64) {
    let slot = state.layout_slot(None);
    {
        let mut options = state
            .layouts()
            .get(&slot)
            .cloned()
            .unwrap_or_default()
            .options;
        options.main_pane_ratio = ratio;
        tessera_core::commands::apply_command(
            state,
            tessera_core::commands::Command::RestoreSlotOptions {
                workspace: slot.workspace,
                output: slot.output,
                options,
            },
        )
        .unwrap();
    }
}

fn ratio(state: &Session) -> f64 {
    state.effective(None).options.main_pane_ratio
}

/// `count` windows tiled by `layout` in a 2000x1000 area at ratio 0.5.
fn state(layout: LayoutId, count: usize) -> Session {
    let mut state = Session::default();
    state.set_work_area(OutputId::new(0), rect(0, 0, 2000, 1000));
    state.set_output_layout(OutputId::new(0), layout);
    set_ratio(&mut state, 0.5);
    state.windows = (0..count as u64)
        .map(|id| (WindowId::new(id), window(id)))
        .collect();
    state
}

/// Re-tiles at `ratio`, each window reporting the frame the layout gave it, as a
/// backend snapshot does.
fn tiled(layout: LayoutId, count: usize, ratio: f64) -> Session {
    let mut state = state(layout, count);
    set_ratio(&mut state, ratio);
    let placements = state
        .placements_for_output(OutputId::new(0))
        .expect("layout must compute");
    for placement in placements {
        let window = state
            .window_mut(placement.window)
            .expect("placed window exists");
        window.observed.frame = Some(placement.frame);
        window.observed.client = Some(placement.frame);
    }
    state
}

fn frame_of(state: &Session, id: u64) -> Rect {
    state
        .placements_for_output(OutputId::new(0))
        .expect("layout must compute")
        .iter()
        .find(|placement| placement.window == WindowId::new(id))
        .expect("window must be placed")
        .frame
}

/// Applies the recommended ratio and asserts the layout then reproduces the
/// resized frame within pixel rounding.
fn assert_resize_reproduced(state: &mut Session, id: u64, target: Rect) {
    let recommended = state
        .recommend_main_pane_ratio(WindowId::new(id), target)
        .expect("resize must recommend a ratio");
    set_ratio(state, recommended);
    let frame = frame_of(state, id);
    assert!(
        frame.width().abs_diff(target.width()) <= ROUNDING_PX as u32
            && frame.height().abs_diff(target.height()) <= ROUNDING_PX as u32,
        "ratio {recommended} produced {frame:?}, expected {target:?}"
    );
}

#[test]
fn column_secondary_resize_recommends_boundary_ratio() {
    let mut state = state(LayoutId::Column, 2);
    assert_eq!(frame_of(&state, 1), rect(1000, 0, 1000, 1000));

    // Dragging the main/secondary boundary left by 300px.
    let target = rect(700, 0, 1300, 1000);
    assert_resize_reproduced(&mut state, 1, target);
    assert!((ratio(&state) - 0.35).abs() < 0.01);
}

#[test]
fn column_main_resize_recommends_ratio() {
    let mut state = state(LayoutId::Column, 2);
    let target = rect(0, 0, 1400, 1000);
    assert_resize_reproduced(&mut state, 0, target);
    assert!((ratio(&state) - 0.7).abs() < 0.01);
}

#[test]
fn column_main_pane_count_resize_scales_group() {
    let mut state = state(LayoutId::Column, 3);
    let slot = state.layout_slot(None);
    {
        let mut options = state
            .layouts()
            .get(&slot)
            .cloned()
            .unwrap_or_default()
            .options;
        options.main_pane_count = 2;
        tessera_core::commands::apply_command(
            &mut state,
            tessera_core::commands::Command::RestoreSlotOptions {
                workspace: slot.workspace,
                output: slot.output,
                options,
            },
        )
        .unwrap();
    }

    // The second main cell grows to 700px: the whole main group follows, so
    // the cell ends at 700..1400.
    let target = rect(700, 0, 700, 1000);
    assert_resize_reproduced(&mut state, 1, target);
    assert!((ratio(&state) - 0.7).abs() < 0.01);
}

#[test]
fn tall_secondary_resize_recommends_ratio() {
    let mut state = state(LayoutId::Tall, 3);
    // The secondary column is dragged to 800px wide, against the screen edge.
    let target = rect(1200, 0, 800, 500);
    assert_resize_reproduced(&mut state, 1, target);
    // The secondary pane shrank to 800px, so the main pane grows to 1200px.
    assert!((ratio(&state) - 0.6).abs() < 0.01);
}

#[test]
fn row_resize_recommends_ratio_from_height() {
    let mut state = state(LayoutId::Row, 2);
    let before = frame_of(&state, 0);
    let target = rect(before.x(), before.y(), before.width(), 300);
    assert_resize_reproduced(&mut state, 0, target);
}

#[test]
fn middle_wide_resize_reproduces_target_width() {
    let mut state = state(LayoutId::MiddleWide, 3);
    let before = frame_of(&state, 0);
    // The centred main window grows by the same amount on both sides.
    let target = rect(
        before.x() - (1200 - before.width() as i32) / 2,
        before.y(),
        1200,
        before.height(),
    );
    assert_resize_reproduced(&mut state, 0, target);
}

#[test]
fn fullscreen_resize_is_ignored() {
    let state = state(LayoutId::Maximized, 2);
    assert_eq!(
        state.recommend_main_pane_ratio(WindowId::new(0), rect(0, 0, 900, 700)),
        None,
        "fullscreen has no adjustable split"
    );
}

#[test]
fn floating_layout_resize_is_ignored() {
    let state = state(LayoutId::Floating, 2);
    assert_eq!(
        state.recommend_main_pane_ratio(WindowId::new(0), rect(0, 0, 900, 700)),
        None,
        "floating layouts leave geometry to the user"
    );
}

#[test]
fn four_column_resize_preserves_layout() {
    let state = state(LayoutId::FourColumnLeft, 4);
    assert_eq!(
        state.recommend_main_pane_ratio(WindowId::new(1), rect(200, 0, 800, 1000)),
        None,
        "four-column ignores main_pane_ratio upstream"
    );
}

#[test]
fn bsp_has_no_main_pane_ratio_but_its_splits_take_the_resize() {
    let mut state = state(LayoutId::Bsp, 3);
    let target = rect(200, 0, 900, 1000);
    assert_eq!(
        state.recommend_main_pane_ratio(WindowId::new(1), target),
        None,
        "bsp has no main pane: its splits keep their own ratios"
    );
    assert!(state.resize_bsp_split(WindowId::new(1), target));
}

#[test]
fn already_matching_target_is_ignored() {
    let state = state(LayoutId::Column, 2);
    let current = frame_of(&state, 1);
    assert_eq!(
        state.recommend_main_pane_ratio(WindowId::new(1), current),
        None
    );
}

#[test]
fn margins_do_not_distort_resize_ratio() {
    let mut state = state(LayoutId::Column, 2);
    state.update_policy(|policy| {
        policy.window_frame_margins = WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 10,
        }
    });

    let before = frame_of(&state, 1);
    // Same boundary drag as the margin-free case: 300px left.
    let target = rect(
        before.x() - 300,
        before.y(),
        before.width() + 300,
        before.height(),
    );
    assert_resize_reproduced(&mut state, 1, target);
}

#[test]
fn floating_window_resize_is_ignored() {
    let mut state = state(LayoutId::Column, 2);
    state
        .window_mut(WindowId::new(1))
        .unwrap()
        .model
        .set_user_float(true);
    assert_eq!(
        state.recommend_main_pane_ratio(WindowId::new(1), rect(1000, 0, 1000, 1000)),
        None
    );
}

#[test]
fn a_resize_on_the_fixed_axis_is_ignored() {
    // (layout, window, x shift, y shift, width shrink, height shrink)
    let cases = [
        (LayoutId::Row, 0, 0, 0, 400, 0),
        (LayoutId::Column, 1, 0, 20, 0, 40),
    ];
    for (layout, id, dx, dy, dw, dh) in cases {
        let state = state(layout, 2);
        let before = frame_of(&state, id);
        let target = rect(
            before.x() + dx,
            before.y() + dy,
            before.width() - dw,
            before.height() - dh,
        );
        assert_eq!(
            state.recommend_main_pane_ratio(WindowId::new(id), target),
            None,
            "{layout:?} is not adjustable along the resized axis"
        );
    }
}

/// A window that took the whole work area (a zoom) is a frame no ratio gives: the
/// nearest one, 0.95 or 0.05, would leave the other windows a strip.
#[test]
fn a_window_as_large_as_the_work_area_recommends_no_ratio() {
    for (layout, count) in [
        (LayoutId::Column, 2),
        (LayoutId::Tall, 3),
        (LayoutId::Wide, 3),
        (LayoutId::ThreeColumnRight, 3),
        (LayoutId::WidescreenTall, 3),
    ] {
        let state = tiled(layout, count, 0.5);
        for id in 0..count as u64 {
            assert_eq!(
                state.recommend_main_pane_ratio(WindowId::new(id), rect(0, 0, 2000, 1000)),
                None,
                "{layout:?} window {id}"
            );
        }
    }
}

#[test]
fn tiny_resize_within_rounding_tolerance_is_ignored() {
    let state = state(LayoutId::Column, 2);
    let before = frame_of(&state, 1);
    let target = rect(
        before.x() - 2,
        before.y(),
        before.width() + 2,
        before.height(),
    );
    assert_eq!(
        state.recommend_main_pane_ratio(WindowId::new(1), target),
        None
    );
}

#[test]
fn resize_of_window_outside_scope_is_ignored() {
    let mut state = state(LayoutId::Column, 2);
    state.update_policy(|policy| {
        policy.scope = tessera_core::model::TilingScope::Output(OutputId::new(1))
    });
    assert_eq!(
        state.recommend_main_pane_ratio(WindowId::new(0), rect(0, 0, 900, 1000)),
        None
    );
}

#[test]
fn a_window_held_at_its_learned_floor_does_not_move_the_ratio() {
    // Column layout, 3 windows over 2000px at ratio 0.5: the secondary
    // columns are 500px. Window 1 learned it cannot be narrower than 640px,
    // so the applied layout gives it 640px and takes the rest from window 2.
    let mut state = state(LayoutId::Column, 3);
    state.record_learned_minimum(
        WindowId::new(1),
        tessera_core::overflow::LearnedMinimum {
            width: 640,
            height: 0,
        },
    );
    let applied = frame_of(&state, 1);
    assert_eq!(applied.width(), 640);

    // The window reports exactly the frame the layout applied (an echo, or a
    // client honouring its own minimum). That frame is already reproduced, so
    // no ratio may be recommended: the unconstrained model saw 500px here and
    // rewrote the ratio on every echo, which re-tiled every window in a loop.
    for id in 0..3 {
        let frame = frame_of(&state, id);
        assert_eq!(
            state.recommend_main_pane_ratio(WindowId::new(id), frame),
            None,
            "window {id} at its applied frame {frame:?}"
        );
    }
}

#[test]
fn a_resize_under_learned_floors_is_reproduced_by_the_applied_layout() {
    let mut state = state(LayoutId::Column, 3);
    state.record_learned_minimum(
        WindowId::new(1),
        tessera_core::overflow::LearnedMinimum {
            width: 640,
            height: 0,
        },
    );
    // The user widens the main column from 1000px to 1200px.
    let main = frame_of(&state, 0);
    let target = rect(main.x(), main.y(), 1200, main.height());
    assert_resize_reproduced(&mut state, 0, target);
    assert!(frame_of(&state, 1).width() >= 640, "the floor still holds");
}

/// Dragging the left edge of a middle window must either be refused or
/// produce a layout in which that edge is where the user put it: a ratio that
/// matches the width but slides the window along (neighbours absorbing the
/// change) is not what was dragged.
#[test]
fn a_middle_window_edge_drag_never_slides_the_window() {
    for layout in [LayoutId::Column, LayoutId::Row, LayoutId::Wide] {
        for count in 3..=5usize {
            for id in 1..count as u64 - 1 {
                let mut state = state(layout, count);
                for index in 0..count as u64 {
                    let frame = frame_of(&state, index);
                    state
                        .window_mut(WindowId::new(index))
                        .unwrap()
                        .observed
                        .frame = Some(frame);
                }
                let before = frame_of(&state, id);
                let target = rect(
                    before.x() - 100,
                    before.y(),
                    before.width() + 100,
                    before.height(),
                );
                // As live: the window already reports the dragged frame.
                state.window_mut(WindowId::new(id)).unwrap().observed.frame = Some(target);
                let Some(recommended) = state.recommend_main_pane_ratio(WindowId::new(id), target)
                else {
                    continue;
                };
                set_ratio(&mut state, recommended);
                let reached = frame_of(&state, id);
                assert!(
                    (reached.x() - target.x()).abs() <= ROUNDING_PX,
                    "{layout:?} x{count} window {id}: asked {target:?}, ratio {recommended} slid it to {reached:?}"
                );
            }
        }
    }
}

/// The drag's live frame is what the window reports until the layout moves it.
fn show_live_frame(state: &mut Session, id: u64, frame: Rect) {
    let window = state.window_mut(WindowId::new(id)).expect("window exists");
    window.observed.frame = Some(frame);
}

/// The release of a drag re-reports its last live frame: nothing moved since,
/// so it must not move the border back.
#[test]
fn the_release_of_a_drag_keeps_the_ratio_the_last_live_step_set() {
    let mut state = tiled(LayoutId::Column, 3, 0.5);
    let start = frame_of(&state, 1);
    let live = rect(start.x(), start.y(), start.width() + 80, start.height());

    // Live step: the window still reports the frame the drag started from.
    let stepped = state
        .recommend_main_pane_ratio(WindowId::new(1), live)
        .expect("the first live step recommends a ratio");
    set_ratio(&mut state, stepped);
    // The next snapshot shows the dragged frame the pointer made.
    show_live_frame(&mut state, 1, live);

    // Release: the same frame again.
    let released = state.recommend_main_pane_ratio(WindowId::new(1), live);
    assert!(
        released.is_none_or(|ratio| (ratio - stepped).abs() < 0.002),
        "release moved the ratio from {stepped} to {released:?}"
    );
}

/// The left edge of a secondary column is the main border: it follows the
/// pointer, the main column gives up exactly what the drag took.
#[test]
fn a_secondary_left_edge_drag_moves_the_main_border_with_the_pointer() {
    let mut state = tiled(LayoutId::Column, 3, 0.5);
    let start = frame_of(&state, 1);
    let target = rect(
        start.x() - 300,
        start.y(),
        start.width() + 300,
        start.height(),
    );
    let ratio = state
        .recommend_main_pane_ratio(WindowId::new(1), target)
        .expect("the main border can follow the pointer");
    set_ratio(&mut state, ratio);
    let reached = state.placements_for_output(OutputId::new(0)).unwrap();
    let second = reached
        .iter()
        .find(|placement| placement.window == WindowId::new(1))
        .unwrap()
        .frame;
    assert!(
        (second.x() - target.x()).abs() <= ROUNDING_PX,
        "main border at {} not {}",
        second.x(),
        target.x()
    );
}

/// Rows put the grabbed edge on the y axis: the same edge rule applies there.
#[test]
fn a_row_top_edge_drag_moves_the_main_border_with_the_pointer() {
    let mut state = tiled(LayoutId::Row, 3, 0.5);
    let start = frame_of(&state, 1);
    let target = rect(
        start.x(),
        start.y() - 150,
        start.width(),
        start.height() + 150,
    );
    let ratio = state
        .recommend_main_pane_ratio(WindowId::new(1), target)
        .expect("the main border can follow the pointer");
    set_ratio(&mut state, ratio);
    let second = state
        .placements_for_output(OutputId::new(0))
        .unwrap()
        .iter()
        .find(|placement| placement.window == WindowId::new(1))
        .unwrap()
        .frame;
    assert!(
        (second.y() - target.y()).abs() <= ROUNDING_PX,
        "main border at {} not {}",
        second.y(),
        target.y()
    );
}

/// An edge no ratio moves (the outer screen edge, the far edge of the last
/// column) is not a ratio: the user's ratio stays.
#[test]
fn dragging_an_edge_no_ratio_can_move_leaves_the_ratio_alone() {
    let state = tiled(LayoutId::Column, 2, 0.65);
    let main = frame_of(&state, 0);
    let last = frame_of(&state, 1);
    // The last column's right edge is the screen edge, pulled in by 100.
    let inward = rect(last.x(), last.y(), last.width() - 100, last.height());
    assert_eq!(
        state.recommend_main_pane_ratio(WindowId::new(1), inward),
        None
    );
    // The main column's left edge is the screen edge, pulled in by 100.
    let main_in = rect(main.x() + 100, main.y(), main.width() - 100, main.height());
    assert_eq!(
        state.recommend_main_pane_ratio(WindowId::new(0), main_in),
        None
    );

    let rows = tiled(LayoutId::Row, 2, 0.65);
    let top = frame_of(&rows, 0);
    let down = rect(top.x(), top.y() + 100, top.width(), top.height() - 100);
    assert_eq!(rows.recommend_main_pane_ratio(WindowId::new(0), down), None);
}

#[test]
fn last_resize_step_survives_either_snapshot_order() {
    let expected = tiled(LayoutId::Column, 2, 0.63);
    let target = frame_of(&expected, 0);
    for read_first in [true, false] {
        let mut session = tiled(LayoutId::Column, 2, 0.5);
        if read_first {
            let observed = &mut session.window_mut(WindowId::new(0)).unwrap().observed;
            observed.frame = Some(target);
            observed.client = Some(target);
        }
        assert_resize_reproduced(&mut session, 0, target);
        let neighbour = frame_of(&session, 1);
        let rest = frame_of(&expected, 1);
        assert!(neighbour.x().abs_diff(rest.x()) <= 2);
        assert!(neighbour.width().abs_diff(rest.width()) <= 2);
    }
}

#[test]
fn last_resize_step_without_motion_keeps_the_ratio() {
    let session = tiled(LayoutId::Column, 2, 0.5);
    assert_eq!(
        session.recommend_main_pane_ratio(WindowId::new(0), frame_of(&session, 0)),
        None
    );
}

#[test]
fn derived_tall_main_drag_follows_pointer_and_stops_at_floor() {
    use tessera_core::overflow::LearnedMinimum;

    let mut state = state(LayoutId::Tall, 3);
    state.set_declared_minimum(
        WindowId::new(1),
        LearnedMinimum {
            width: 0,
            height: 600,
        },
    );
    state.set_declared_minimum(
        WindowId::new(2),
        LearnedMinimum {
            width: 800,
            height: 600,
        },
    );
    for placement in state.placements_for_output(OutputId::new(0)).unwrap() {
        state.window_mut(placement.window).unwrap().observed.frame = Some(placement.frame);
    }
    let ratio = state
        .recommend_main_pane_ratio(WindowId::new(0), rect(0, 0, 900, 1000))
        .unwrap();
    set_ratio(&mut state, ratio);
    assert_eq!(frame_of(&state, 0).width(), 900);
    assert_eq!(frame_of(&state, 1).width(), 300);
    assert_eq!(frame_of(&state, 2).width(), 800);
    let ratio = state
        .recommend_main_pane_ratio(WindowId::new(0), rect(0, 0, 1500, 1000))
        .unwrap();
    set_ratio(&mut state, ratio);
    assert_eq!(frame_of(&state, 0).width(), 1100);
    assert_eq!(frame_of(&state, 1).width(), 100);
    assert_eq!(frame_of(&state, 2).width(), 800);
}

#[test]
fn mac_picture_scenarios_keep_three_windows_disjoint() {
    use tessera_core::overflow::LearnedMinimum;
    let mut state = state(LayoutId::Tall, 3);
    let output = OutputId::new(0);
    let area = rect(0, 40, 1800, 1129);
    state.set_work_area(output, area);
    state.update_policy(|policy| {
        policy.window_frame_margins = WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 5,
        }
    });
    state.set_declared_minimum(
        WindowId::new(1),
        LearnedMinimum {
            width: 0,
            height: 600,
        },
    );
    state.set_declared_minimum(
        WindowId::new(2),
        LearnedMinimum {
            width: 800,
            height: 600,
        },
    );
    for (ratio, expected) in [
        (
            0.55,
            [
                rect(5, 45, 684, 1119),
                rect(694, 45, 296, 1119),
                rect(995, 45, 800, 1119),
            ],
        ),
        (
            0.63,
            [
                rect(5, 45, 741, 1119),
                rect(751, 45, 239, 1119),
                rect(995, 45, 800, 1119),
            ],
        ),
        (
            0.46,
            [
                rect(5, 45, 611, 1119),
                rect(621, 45, 369, 1119),
                rect(995, 45, 800, 1119),
            ],
        ),
    ] {
        set_ratio(&mut state, ratio);
        let placements = state.placements_for_output(output).unwrap();
        let frames: Vec<_> = placements.iter().map(|placement| placement.frame).collect();
        assert_eq!(frames, expected, "ratio {ratio}");
        for (index, frame) in frames.iter().enumerate() {
            assert_eq!(area.intersection(*frame), Some(*frame));
            assert!(
                frames[index + 1..]
                    .iter()
                    .all(|other| frame.intersection(*other).is_none())
            );
        }
    }
    state.set_declared_minimum(
        WindowId::new(2),
        LearnedMinimum {
            width: 0,
            height: 600,
        },
    );
    let frames: Vec<_> = state
        .placements_for_output(output)
        .unwrap()
        .iter()
        .map(|placement| placement.frame)
        .collect();
    assert_eq!(
        frames,
        [
            rect(5, 45, 821, 1119),
            rect(831, 45, 480, 1119),
            rect(1316, 45, 479, 1119)
        ]
    );
}

#[test]
fn mac_picture_overflow_float_stays_inside_when_no_arrangement_fits() {
    use tessera_core::overflow::{
        LearnedMinimum, OverflowAction, OverflowPolicy, floors_fit, overflow_float_frame,
        resolve_for_window,
    };
    let mut state = state(LayoutId::Tall, 3);
    let output = OutputId::new(0);
    let area = rect(0, 40, 1800, 1129);
    state.set_work_area(output, area);
    for id in 0..3 {
        state.set_declared_minimum(
            WindowId::new(id),
            LearnedMinimum {
                width: 800,
                height: 600,
            },
        );
    }
    assert!(!floors_fit(&state, output));
    assert_eq!(
        resolve_for_window(&state, WindowId::new(2), OverflowPolicy::Float),
        OverflowAction::Float
    );
    let frame = overflow_float_frame(
        rect(995, 650, 800, 600),
        area,
        LearnedMinimum {
            width: 800,
            height: 600,
        },
    );
    assert_eq!(frame, rect(995, 569, 800, 600));
    assert_eq!(area.intersection(frame), Some(frame));
}
