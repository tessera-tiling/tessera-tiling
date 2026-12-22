// SPDX-License-Identifier: GPL-3.0-or-later
//! A window dropped with the pointer belongs to the monitor under the pointer, whatever the
//! last inventory said: three windows in columns on A, four in a grid on B.

use crate::tiling_geometry::common;
use common::*;

use tessera_backend::{BackendEvent, DropTarget, Snapshot, WindowId};
use tessera_core::geometry::Rect;
use tessera_core::model::TilingScope;
use tessera_core::{Command, OutputId};

/// The padding leaves a strip of every work area that no tile covers.
const DESK: &str = "\
per-workspace-layouts: false
layouts: [column, grid]
independent-layouts-per-output: true
tessera-output-layouts: { A: column, B: grid }
screen-padding-top: 100
";
const DRAGGED: u64 = 2;
/// In the strip of B that no tile covers.
const FREE_ON_B: DropTarget = DropTarget::Position { x: 1500, y: 20 };

fn desk() -> Fixture {
    desk_with("")
}

fn desk_with(extra: &str) -> Fixture {
    let mut inventory = snapshot();
    inventory.windows = (1..=7)
        .map(|id| {
            let (output, x) = if id <= 3 {
                (SCREEN_A, 10)
            } else {
                (SCREEN_B, 1010)
            };
            window(id, output, rect(x, 10, 640, 600))
        })
        .collect();
    let mut fx = fixture_with(&format!("{DESK}{extra}"), Some(inventory));
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    fx.tick();
    fx.tick();
    assert_eq!(tiled(&fx, "A"), [1, 2, 3]);
    assert_eq!(tiled(&fx, "B"), [4, 5, 6, 7]);
    fx
}

fn tiled(fx: &Fixture, monitor: &str) -> Vec<u64> {
    let output: OutputId = output_id(&fx.session, monitor);
    let ids = fx.session.state().tiled_window_ids(output);
    ids.into_iter().map(WindowId::raw).collect()
}

fn frame_of(fx: &Fixture, id: u64) -> Rect {
    let inventory = fx.shared.inventory.lock().unwrap();
    let inventory: &Snapshot = inventory.as_ref().unwrap();
    inventory.window(WindowId::new(id)).unwrap().frame
}

/// Releases the dragged window at `target`; `seen_on_b` tells whether the inventory of that
/// tick already lists it there.
fn drop_at(fx: &mut Fixture, target: DropTarget, seen_on_b: bool) {
    let frame = rect(1300, 10, 333, 700);
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let windows = &mut inventory.as_mut().unwrap().windows;
        let info = windows.iter_mut().find(|w| w.window.raw() == DRAGGED);
        let info = info.unwrap();
        info.frame = frame;
        info.client = frame;
        info.output = Some(if seen_on_b { SCREEN_B } else { SCREEN_A });
    }
    fx.push_event(BackendEvent::WindowDropped {
        window: WindowId::new(DRAGGED),
        target,
    });
    for _ in 0..3 {
        fx.tick();
    }
}

fn user_float(fx: &Fixture) -> Option<bool> {
    let window = fx.session.state().window(WindowId::new(DRAGGED)).unwrap();
    window.model.user_float()
}

#[test]
fn a_window_dropped_on_another_monitor_joins_its_tiling() {
    for seen_on_b in [false, true] {
        let mut fx = desk();
        drop_at(&mut fx, FREE_ON_B, seen_on_b);
        assert_eq!(user_float(&fx), None, "seen on B: {seen_on_b}");
        assert_eq!(tiled(&fx, "A"), [1, 3], "seen on B: {seen_on_b}");
        assert_eq!(tiled(&fx, "B"), [4, 5, 6, 7, 2], "seen on B: {seen_on_b}");
        let tile = frame_of(&fx, DRAGGED);
        assert!(tile.x() >= 1000 && tile.y() >= 100, "a slot of B: {tile:?}");
        assert_eq!(frame_of(&fx, 1).width(), 500, "A takes the freed place");
    }
}

#[test]
fn a_window_dropped_on_a_monitor_out_of_scope_floats_there() {
    let mut fx = desk();
    let a = output_id(&fx.session, "A");
    fx.handle(Input::Command(Command::SelectScope(TilingScope::Output(a))))
        .unwrap();
    drop_at(&mut fx, FREE_ON_B, true);
    assert_eq!(user_float(&fx), Some(true));
    assert_eq!(frame_of(&fx, DRAGGED), rect(1300, 10, 333, 700));
}

#[test]
fn a_window_dropped_outside_every_monitor_floats() {
    let mut fx = desk();
    drop_at(&mut fx, DropTarget::Position { x: 5000, y: 20 }, false);
    assert_eq!(user_float(&fx), Some(true));
}

#[test]
fn a_drop_the_backend_cannot_place_keeps_the_tile() {
    let mut fx = desk();
    drop_at(&mut fx, DropTarget::Unknown, false);
    assert_eq!(user_float(&fx), None);
    assert_eq!(tiled(&fx, "A"), [1, 2, 3]);
}

#[test]
fn a_window_the_user_floated_stays_floating_when_it_is_dropped_on_another_monitor() {
    for target in [FREE_ON_B, DropTarget::Position { x: 1200, y: 300 }] {
        let mut fx = desk();
        fx.handle(Input::Command(Command::SetWindowFloating {
            window: WindowId::new(DRAGGED),
            floating: true,
        }))
        .unwrap();
        drop_at(&mut fx, target, true);
        assert_eq!(user_float(&fx), Some(true), "{target:?}");
        assert_eq!(tiled(&fx, "B"), [4, 5, 6, 7], "{target:?}");
        assert_eq!(frame_of(&fx, DRAGGED), rect(1300, 10, 333, 700));
    }
}

/// Over window 6, the third of the grid of B.
const OVER_6: DropTarget = DropTarget::Position { x: 1700, y: 300 };

/// The user drags window 2 of A over B and releases it at `target`; `observed` tells whether
/// an inventory read during the drag already lists it on B.
fn drag_to_b(fx: &mut Fixture, target: DropTarget, observed: bool) {
    let window = WindowId::new(DRAGGED);
    let frame = rect(1300, 10, 333, 700);
    fx.shared.held.lock().unwrap().insert(window);
    fx.push_event(BackendEvent::WindowDragged { window, frame });
    fx.tick();
    if observed {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let windows = &mut inventory.as_mut().unwrap().windows;
        let info = windows.iter_mut().find(|w| w.window == window).unwrap();
        info.output = Some(SCREEN_B);
        drop(inventory);
        fx.push_event(BackendEvent::WindowDragged { window, frame });
        fx.tick();
    }
    let seen = fx.session.state().window(window).unwrap().output();
    assert_eq!(seen == output_id(&fx.session, "B"), observed, "the setup");
    fx.shared.held.lock().unwrap().clear();
    drop_at(fx, target, observed);
}

#[test]
fn a_window_dropped_over_a_window_of_another_monitor_trades_places_with_it() {
    let over = DropTarget::OverWindow(WindowId::new(6));
    for (target, observed) in [(OVER_6, false), (OVER_6, true), (over, false), (over, true)] {
        let mut fx = desk();
        let (slot_2, slot_6) = (frame_of(&fx, 2), frame_of(&fx, 6));
        drag_to_b(&mut fx, target, observed);
        let case = format!("{target:?}, observed: {observed}");
        assert_eq!(tiled(&fx, "A"), [1, 6, 3], "{case}");
        assert_eq!(tiled(&fx, "B"), [4, 5, 2, 7], "{case}");
        assert_eq!(frame_of(&fx, 6), slot_2, "{case}");
        assert_eq!(frame_of(&fx, DRAGGED), slot_6, "{case}");
    }
}

#[test]
fn a_window_dropped_over_another_monitor_with_the_mouse_swap_off_joins_it() {
    for observed in [false, true] {
        let mut fx = desk_with("mouse-swaps-windows: false\n");
        drag_to_b(&mut fx, OVER_6, observed);
        assert_eq!(tiled(&fx, "A"), [1, 3], "observed: {observed}");
        assert_eq!(tiled(&fx, "B"), [4, 5, 6, 7, 2], "observed: {observed}");
    }
}

#[test]
fn a_drop_over_a_window_the_user_floated_leaves_that_window_alone() {
    let mut fx = desk();
    fx.handle(Input::Command(Command::SetWindowFloating {
        window: WindowId::new(6),
        floating: true,
    }))
    .unwrap();
    fx.tick();
    let floated = frame_of(&fx, 6);
    drag_to_b(&mut fx, FREE_ON_B, false);
    assert_eq!(frame_of(&fx, 6), floated);
    assert_eq!(tiled(&fx, "A"), [1, 3]);
    assert_eq!(tiled(&fx, "B"), [4, 5, 7, 2]);
}

fn only_a_in_scope() -> Fixture {
    let mut fx = desk();
    let a = output_id(&fx.session, "A");
    fx.handle(Input::Command(Command::SelectScope(TilingScope::Output(a))))
        .unwrap();
    fx
}

#[test]
fn a_window_of_a_monitor_out_of_scope_is_no_swap_partner() {
    let mut fx = only_a_in_scope();
    drag_to_b(&mut fx, OVER_6, false);
    assert_eq!(user_float(&fx), Some(true));
    assert_eq!(tiled(&fx, "A"), [1, 3]);
}

#[test]
fn a_drag_inside_a_monitor_out_of_scope_is_no_choice_to_float() {
    let mut fx = only_a_in_scope();
    fx.push_event(BackendEvent::WindowDropped {
        window: WindowId::new(4),
        target: FREE_ON_B,
    });
    fx.tick();
    let state = fx.session.state();
    let inside = state.window(WindowId::new(4)).unwrap();
    assert_eq!(inside.model.user_float(), None);
}

/// A gesture that ends as a resize has no drop: the monitor it began on says nothing about the
/// next drag of the window.
#[test]
fn a_drag_that_ended_as_a_resize_does_not_decide_the_next_drop() {
    let mut fx = desk();
    let window = WindowId::new(DRAGGED);
    let frame = frame_of(&fx, DRAGGED);
    fx.push_event(BackendEvent::WindowDragged { window, frame });
    fx.push_event(BackendEvent::WindowResizedByMouse { window, frame });
    fx.tick();
    let output = output_id(&fx.session, "B");
    fx.handle(Input::Command(Command::MoveWindowToOutput {
        window,
        output,
    }))
    .unwrap();
    fx.tick();
    assert_eq!(tiled(&fx, "B"), [4, 5, 6, 7, 2], "the setup");

    let over = DropTarget::OverWindow(WindowId::new(4));
    fx.push_event(BackendEvent::WindowDragged { window, frame });
    drop_at(&mut fx, over, true);
    assert_eq!(tiled(&fx, "A"), [1, 3]);
    assert_eq!(tiled(&fx, "B"), [2, 5, 6, 7, 4]);
}

#[path = "drop_on_monitor/bsp.rs"]
mod bsp;
#[path = "drop_on_monitor/tiling_off.rs"]
mod tiling_off;

#[test]
fn a_swap_command_leaves_a_monitor_outside_the_scope_alone() {
    let mut fx = only_a_in_scope();
    fx.tick();
    let before = [2, 6].map(|id| frame_of(&fx, id));
    let [left, right] = [2, 6].map(WindowId::new);
    for (left, right) in [(left, right), (right, left)] {
        fx.handle(Input::Command(Command::SwapWindows { left, right }))
            .unwrap();
        fx.tick();
        assert_eq!([2, 6].map(|id| frame_of(&fx, id)), before);
    }
}
