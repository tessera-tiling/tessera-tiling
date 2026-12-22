// SPDX-License-Identifier: GPL-3.0-or-later
//! A pointer drag on any internal BSP edge moves only the split that owns the
//! edge, and the new split position survives every later retile, window
//! churn and a serde round trip. This is a deliberate divergence from
//! Amethyst, whose BSP splits are fixed at 50/50 (i3, bspwm and yabai keep a
//! ratio per split).

use crate::resize::windows::window_on;

use tessera_core::commands::{Command, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::bsp::BspTree;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::{OutputId, Session, TilingScope, WorkspaceId};
use tessera_core::observed::Window;
use tessera_core::overflow::LearnedMinimum;

const OUTPUT: OutputId = OutputId::new(0);

use crate::resize::rects::rect;

fn small_window(id: u64) -> Window {
    let mut w = window_on(id, OUTPUT, WorkspaceId::new(0));
    w.observed.client = Rect::new(0, 0, 100, 100);
    w
}

/// `count` windows added one after another, each splitting the previous one:
/// 2 -> `[0 | 1]`, 3 -> `[0 | 1 / 2]`, 4 -> `[0 | 1 / (2 | 3)]`.
fn state(count: u64) -> Session {
    state_with(LayoutId::Bsp, count)
}

fn state_with(layout: LayoutId, count: u64) -> Session {
    let mut state = Session::default();
    state.set_work_area(OUTPUT, rect(0, 0, 2000, 1000));
    state.set_output_layout(OUTPUT, layout);
    for id in 0..count {
        apply_command(&mut state, Command::AddWindow(Box::new(small_window(id)))).unwrap();
    }
    state
}

fn frame_of(state: &Session, id: u64) -> Rect {
    state
        .placements_for_output(OUTPUT)
        .expect("layout must compute")
        .iter()
        .find(|placement| placement.window == WindowId::new(id))
        .expect("window must be placed")
        .frame
}

fn ratios(state: &Session) -> Vec<u16> {
    state.areas[&(WorkspaceId::new(0), OUTPUT)]
        .bsp
        .as_ref()
        .unwrap()
        .split_ratios()
}

fn close_enough(frame: Rect, target: Rect) -> bool {
    frame.width().abs_diff(target.width()) <= 1 && frame.height().abs_diff(target.height()) <= 1
}

/// `(x, y, width, height)` of the frame the pointer left a window with.
type Frame = (i32, i32, u32, u32);

/// (windows, dragged window, frame the pointer left it with, split that moves).
const DRAGS: [(u64, u64, Frame, usize); 8] = [
    // `[0 | 1]`: the right edge of 0 and the left edge of 1 are one split.
    (2, 0, (0, 0, 1200, 1000), 0),
    (2, 1, (800, 0, 1200, 1000), 0),
    // `[0 | 1 / 2]`: the outer split, then the inner one from both sides.
    (3, 0, (0, 0, 700, 1000), 0),
    (3, 1, (1000, 0, 1000, 600), 1),
    (3, 2, (1000, 400, 1000, 600), 1),
    // `[0 | 1 / (2 | 3)]`: the innermost split.
    (4, 2, (1000, 500, 600, 500), 2),
    (4, 3, (1400, 500, 600, 500), 2),
    // The middle split of the same tree, from the window it shrinks.
    (4, 1, (1000, 0, 1000, 700), 1),
];

#[test]
fn dragging_an_internal_edge_persists_after_the_retile() {
    for (count, id, (x, y, width, height), split) in DRAGS {
        let target = rect(x, y, width, height);
        let mut state = state(count);
        let before = ratios(&state);
        assert!(
            before.iter().all(|ratio| *ratio == 500),
            "fresh splits are 50/50"
        );

        assert!(
            state.resize_bsp_split(WindowId::new(id), target),
            "{count} windows, drag {id}: the resize must move a split"
        );

        let after = ratios(&state);
        for (index, (was, now)) in before.iter().zip(&after).enumerate() {
            if index == split {
                assert_ne!(was, now, "{count}/{id}: split {index} must move");
            } else {
                assert_eq!(was, now, "{count}/{id}: split {index} must not move");
            }
        }
        assert!(
            close_enough(frame_of(&state, id), target),
            "{count}/{id}: {:?} is not {target:?}",
            frame_of(&state, id)
        );

        // The next retile (observation, new event) reconciles the tree and
        // must keep the dragged position.
        state.sync_bsp_trees();
        assert!(
            close_enough(frame_of(&state, id), target),
            "{count}/{id}: the retile reverted the drag"
        );
        assert_eq!(ratios(&state), after, "{count}/{id}: ratios changed");
    }
}

#[test]
fn a_corner_drag_moves_one_split_per_axis() {
    // Window 2 of `[0 | 1 / (2 | 3)]` sits in the corner of two splits: its
    // top-right corner moves, the screen edges below and left stay.
    let mut state = state(4);
    let target = rect(1000, 600, 700, 400);
    assert!(state.resize_bsp_split(WindowId::new(2), target));
    state.sync_bsp_trees();
    assert!(
        close_enough(frame_of(&state, 2), target),
        "{:?}",
        frame_of(&state, 2)
    );
    let moved = ratios(&state).iter().filter(|ratio| **ratio != 500).count();
    assert_eq!(moved, 2, "{:?}", ratios(&state));
}

/// A window that took the whole work area (a zoom) is a frame no split gives.
#[test]
fn a_window_as_large_as_the_work_area_moves_no_split() {
    for (count, id) in [(2, 0), (3, 1), (4, 2)] {
        let mut state = state(count);
        let before = frame_of(&state, id);
        assert!(
            !state.resize_bsp_split(WindowId::new(id), rect(0, 0, 2000, 1000)),
            "{count} windows, window {id}: {:?}",
            ratios(&state)
        );
        assert_eq!(frame_of(&state, id), before);
    }
}

#[test]
fn a_drag_that_reproduces_the_current_frame_changes_nothing() {
    let mut state = state(3);
    let current = frame_of(&state, 1);
    assert!(!state.resize_bsp_split(WindowId::new(1), current));
    assert_eq!(ratios(&state), vec![500, 500]);
}

#[test]
fn other_layouts_and_unknown_windows_do_not_resize_a_split() {
    let mut state = state(2);
    assert!(!state.resize_bsp_split(WindowId::new(9), rect(0, 0, 1200, 1000)));
    state.set_output_layout(OUTPUT, LayoutId::Tall);
    assert!(!state.resize_bsp_split(WindowId::new(0), rect(0, 0, 1200, 1000)));
    assert_eq!(ratios(&state), vec![500]);
}

#[test]
fn a_new_window_splits_at_half_and_a_closed_one_leaves_the_other_splits() {
    let mut state = state(3);
    assert!(state.resize_bsp_split(WindowId::new(1), rect(1000, 0, 1000, 600)));
    let moved = ratios(&state);
    assert_eq!(moved[0], 500);
    assert_ne!(moved[1], 500);

    // Window 3 splits the focused window 2 and starts at 50/50.
    apply_command(&mut state, Command::AddWindow(Box::new(small_window(3)))).unwrap();
    let grown = ratios(&state);
    assert_eq!(&grown[..2], &moved[..]);
    assert_eq!(grown[2], 500);

    // Closing it hands its space to the sibling; the rest stays as dragged.
    apply_command(&mut state, Command::RemoveWindow(WindowId::new(3))).unwrap();
    assert_eq!(ratios(&state), moved);

    // Closing the other child of the dragged split drops only that split.
    apply_command(&mut state, Command::RemoveWindow(WindowId::new(2))).unwrap();
    assert_eq!(ratios(&state), vec![500]);
}

#[test]
fn learned_floors_beat_the_dragged_ratio() {
    let mut state = state(2);
    state.record_learned_minimum(
        WindowId::new(1),
        LearnedMinimum {
            width: 900,
            height: 0,
        },
    );
    // The drag asks window 1 to shrink to 400 px; it refuses below 900.
    state.resize_bsp_split(WindowId::new(0), rect(0, 0, 1600, 1000));
    assert!(frame_of(&state, 1).width() >= 900);
    assert_eq!(
        frame_of(&state, 0).width() + frame_of(&state, 1).width(),
        2000
    );
}

#[test]
fn split_ratios_survive_a_serde_round_trip() {
    let mut tree = BspTree::new();
    for id in 0..3 {
        tree.insert(WindowId::new(id));
    }
    tree.remember(&[620, 380]);
    assert_eq!(tree.split_ratios(), vec![620, 380]);
    let restored: BspTree = serde_json::from_str(&serde_json::to_string(&tree).unwrap()).unwrap();
    assert_eq!(restored, tree);
}

#[test]
fn remembered_ratios_wait_for_a_tree_of_the_same_shape() {
    let mut tree = BspTree::new();
    tree.remember(&[700, 300]);
    tree.insert(WindowId::new(1));
    tree.insert(WindowId::new(2));
    assert_eq!(tree.split_ratios(), vec![500], "one split: not the shape");
    tree.insert(WindowId::new(3));
    assert_eq!(tree.split_ratios(), vec![700, 300]);
    // A tree that grew past the remembered shape forgets it.
    tree.insert(WindowId::new(4));
    tree.remove(WindowId::new(4));
    assert_eq!(tree.split_ratios(), vec![700, 300]);
}

#[test]
fn ratios_are_clamped_to_the_usable_range() {
    let mut tree = BspTree::new();
    tree.insert(WindowId::new(1));
    tree.insert(WindowId::new(2));
    tree.remember(&[0]);
    assert_eq!(tree.split_ratios(), vec![100]);
    tree.remember(&[5000]);
    assert_eq!(tree.split_ratios(), vec![900]);
}

/// Whether each pointer-resize entry point (BSP split, line weights, main-pane
/// ratio) acts on window 0 dragged to 1200 px wide, after `prepare` changed
/// the state it runs on.
fn resizers_act(prepare: impl Fn(&mut Session)) -> [bool; 3] {
    let target = rect(0, 0, 1200, 1000);
    let prepared = |layout| {
        let mut state = state_with(layout, 2);
        prepare(&mut state);
        state
    };
    [
        prepared(LayoutId::Bsp).resize_bsp_split(WindowId::new(0), target),
        prepared(LayoutId::FourColumnLeft).resize_line_weights(WindowId::new(0), target),
        prepared(LayoutId::Tall)
            .recommend_main_pane_ratio(WindowId::new(0), target)
            .is_some(),
    ]
}

#[test]
fn resize_guard_rejects_disabled_tiling_out_of_scope_and_floating() {
    assert_eq!(
        resizers_act(|_| {}),
        [true; 3],
        "an eligible window resizes"
    );
    assert_eq!(
        resizers_act(|state| state.update_policy(|policy| policy.tiling_enabled = false)),
        [false; 3],
        "tiling disabled"
    );
    assert_eq!(
        resizers_act(|state| state
            .update_policy(|policy| policy.scope = TilingScope::Output(OutputId::new(1)))),
        [false; 3],
        "output outside the scope"
    );
    assert_eq!(
        resizers_act(|state| {
            state
                .window_mut(WindowId::new(0))
                .unwrap()
                .model
                .floating_by_user = Some(true);
        }),
        [false; 3],
        "floating window"
    );
}
