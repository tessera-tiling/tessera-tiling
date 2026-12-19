// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray's "Reorganize windows now" puts a window the user moved back on its
//! tile, through the same session input the tray activation reaches.

#[allow(unused_imports)]
use crate::ui_and_parity::common;
use common::*;

use tessera_app::wiring::{Input, Reply};
use tessera_core::geometry::Rect;
use tessera_ui::tray::TrayAction;

/// The frame the fake window manager keeps for `window` now.
fn frame_of(fx: &Fixture, window: u64) -> Rect {
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_else(snapshot)
        .windows
        .iter()
        .find(|info| info.window.raw() == window)
        .map(|info| info.frame)
        .expect("the window is in the inventory")
}

/// The user drags window 2 away from its tile.
fn user_moves(fx: &Fixture, window: u64, to: Rect) {
    let mut guard = fx.shared.inventory.lock().unwrap();
    let inventory = guard.get_or_insert_with(snapshot);
    let info = inventory
        .windows
        .iter_mut()
        .find(|info| info.window.raw() == window)
        .expect("the window is in the inventory");
    info.frame = to;
    info.client = to;
}

fn tiled_fixture() -> Fixture {
    let mut fx = fixture(CONFIG);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(tessera_app::wiring::Input::Start).unwrap();
    fx.tick();
    fx
}

#[test]
fn tray_rearrange_restores_a_window_the_user_moved_before_any_tick_saw_it() {
    let mut fx = tiled_fixture();
    let tile = frame_of(&fx, 2);
    let dragged = rect(13, 17, 333, 222);
    user_moves(&fx, 2, dragged);

    let reply = fx
        .session
        .handle(Input::Tray(TrayAction::Reevaluate))
        .result
        .expect("rearrange succeeds");
    assert_eq!(reply, Reply::Applied);

    assert_eq!(
        frame_of(&fx, 2),
        tile,
        "the tray's rearrange must put the moved window back on its tile"
    );
}

#[test]
fn tray_rearrange_restores_a_window_the_user_moved_after_ticks_saw_it() {
    let mut fx = tiled_fixture();
    let tile = frame_of(&fx, 2);
    // The window manager refuses the frames the ticks request, so the ticks
    // see the moved window and leave it displaced.
    *fx.shared.apply_frames.lock().unwrap() = false;
    let dragged = rect(13, 17, 333, 222);
    user_moves(&fx, 2, dragged);
    fx.tick();
    fx.tick();
    assert_eq!(
        frame_of(&fx, 2),
        dragged,
        "precondition: the ticks alone leave the moved window displaced"
    );

    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session
        .handle(Input::Tray(TrayAction::Reevaluate))
        .result
        .expect("rearrange succeeds");

    assert_eq!(
        frame_of(&fx, 2),
        tile,
        "the tray's rearrange must put the moved window back on its tile"
    );
}

/// A window the window manager did not move on the orders it was given exhausts
/// the conciliator's budget and is given up. The user's explicit request
/// ("Reorganize windows now") is a new request: it must be sent again, not
/// swallowed because the same frame is already planned.
#[test]
fn tray_rearrange_sends_again_the_frames_a_given_up_order_left_unapplied() {
    let mut fx = fixture_off_plan(CONFIG);
    let clock = fx.manual_clock();
    fx.handle(Input::Start).unwrap();
    // The window manager ignores every frame request: the budget runs out.
    for _ in 0..12 {
        clock.advance(std::time::Duration::from_secs(2));
        fx.tick();
    }
    let _ = fx.shared.take();
    clock.advance(std::time::Duration::from_secs(2));
    fx.tick();
    assert!(
        !fx.shared
            .take()
            .iter()
            .any(|line| line.starts_with("geometry:")),
        "precondition: the conciliator gave up and sends nothing more by itself"
    );

    // The window manager works again; the user asks for the rearrangement.
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session
        .handle(Input::Tray(TrayAction::Reevaluate))
        .result
        .expect("rearrange succeeds");

    let log = fx.shared.take();
    assert!(
        log.iter().any(|line| line.starts_with("geometry:")),
        "the tray's rearrange must request the frames again, log: {log:?}"
    );
}
