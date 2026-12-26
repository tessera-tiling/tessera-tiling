// SPDX-License-Identifier: GPL-3.0-or-later
//! While the pointer moves a window, the desktop is arranged after the drop.
use crate::tiling_geometry::common;
use common::*;

use std::time::Duration;
use tessera_backend::{BackendEvent, DropTarget, OutputId, WindowId};
use tessera_core::commands::Command;
use tessera_core::geometry::Rect;

const HELD: WindowId = WindowId::new(1);

/// A session whose window 1 the pointer moves.
fn dragging() -> Fixture {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\nmouse-resizes-windows: true\n");
    *fx.shared.apply_frames.lock().unwrap() = true;
    let frame = rect(12, 25, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = frame;
    inventory.windows[0].client = frame;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared.held.lock().unwrap().insert(HELD);
    fx.push_event(BackendEvent::WindowDragged {
        window: HELD,
        frame,
    });
    fx.tick();
    fx
}

/// Window `id` opens on `output`; answers what Tessera sent for it.
fn open(fx: &mut Fixture, id: u64, output: OutputId, frame: Rect) -> Vec<String> {
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .push(window(id, output, frame));
    fx.push_event(BackendEvent::WindowAppeared(WindowId::new(id)));
    fx.tick()
}

fn release(fx: &Fixture) {
    fx.shared.held.lock().unwrap().clear();
}

fn drop_at_its_place(fx: &mut Fixture) -> Vec<String> {
    release(fx);
    fx.push_event(BackendEvent::WindowDropped {
        window: HELD,
        target: DropTarget::Position { x: 100, y: 100 },
    });
    fx.tick()
}

#[test]
fn windows_that_open_during_a_drag_are_arranged_once_at_the_drop() {
    let mut fx = dragging();
    for id in [4, 5] {
        let during = open(&mut fx, id, SCREEN_A, rect(20, 20, 500, 800));
        assert_eq!(count(&during, "geometry:"), 0, "{during:?}");
    }

    let after = drop_at_its_place(&mut fx);
    for id in [1, 2, 4, 5] {
        assert_eq!(count(&after, &format!("geometry:{id}:")), 1, "{after:?}");
    }
    let later = fx.tick();
    assert_eq!(count(&later, "geometry:"), 0, "{later:?}");
}

#[test]
fn a_window_that_opens_on_the_other_monitor_waits_for_the_drop_too() {
    let mut fx = dragging();
    let during = open(&mut fx, 4, SCREEN_B, rect(1300, 20, 500, 800));
    assert_eq!(count(&during, "geometry:"), 0, "{during:?}");

    let after = drop_at_its_place(&mut fx);
    assert_eq!(count(&after, "geometry:4:"), 1, "{after:?}");
}

/// The button is still down, so a backend that reads the button still holds the window.
#[test]
fn the_other_windows_are_arranged_when_the_held_window_closes() {
    let mut fx = dragging();
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .remove(0);
    fx.push_event(BackendEvent::WindowDisappeared(HELD));
    let after = fx.tick();
    assert_eq!(count(&after, "geometry:2:0,0,1000x800"), 1, "{after:?}");
}

#[test]
fn a_drag_that_ends_without_a_drop_does_not_keep_the_arrangement() {
    let mut fx = dragging();
    open(&mut fx, 4, SCREEN_A, rect(20, 20, 500, 800));
    release(&fx);
    let after = fx.tick();
    assert_eq!(count(&after, "geometry:4:"), 1, "{after:?}");
}

#[test]
fn a_drag_whose_end_is_never_told_delays_the_arrangement_for_ten_seconds_only() {
    let mut fx = dragging();
    let clock = fx.manual_clock();
    open(&mut fx, 4, SCREEN_A, rect(20, 20, 500, 800));
    clock.advance(Duration::from_secs(9));
    let during = fx.tick();
    assert_eq!(count(&during, "geometry:4:"), 0, "{during:?}");
    clock.advance(Duration::from_secs(1));
    let after = fx.tick();
    assert_eq!(count(&after, "geometry:4:"), 1, "{after:?}");
}

#[test]
fn a_window_that_opened_during_a_drag_is_arranged_when_paused_tiling_resumes() {
    let mut fx = dragging();
    open(&mut fx, 4, SCREEN_A, rect(20, 20, 500, 800));
    fx.handle(Input::Command(Command::ToggleTiling)).unwrap();
    let paused = drop_at_its_place(&mut fx);
    assert_eq!(count(&paused, "geometry:"), 0, "{paused:?}");
    fx.handle(Input::Command(Command::ToggleTiling)).unwrap();
    let resumed = fx.tick();
    assert_eq!(count(&resumed, "geometry:4:"), 1, "{resumed:?}");
}

#[test]
fn the_neighbour_follows_a_resize_that_began_as_a_move() {
    let mut fx = dragging();
    let frame = rect(0, 0, 600, 800);
    fx.push_event(BackendEvent::WindowResizedByMouse {
        window: HELD,
        frame,
    });
    let during = fx.tick();
    assert_eq!(count(&during, "geometry:2:600,0,400x800"), 1, "{during:?}");
}
