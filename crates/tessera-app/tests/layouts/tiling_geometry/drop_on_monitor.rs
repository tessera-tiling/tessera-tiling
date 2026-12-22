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
    let mut fx = fixture_with(DESK, Some(inventory));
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
    window.model.floating_by_user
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
