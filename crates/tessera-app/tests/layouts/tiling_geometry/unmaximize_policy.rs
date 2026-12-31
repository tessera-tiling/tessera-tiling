// SPDX-License-Identifier: GPL-3.0-or-later
//! Only the application decides that a window leaves the maximized state, and
//! only for a window it is about to place in a tile.
//!
//! A maximized window ignores the frame it is given, so the tile frame of a
//! maximized window is preceded by an unmaximize request. A floating window,
//! a window on another workspace, and every window while tiling is off keep
//! the state the user gave them: the adapter never un-maximizes on its own.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_app::message_ids;
use tessera_backend::{BackendEvent, WindowId};
use tessera_core::WorkspaceId as BackendWorkspaceId;
use tessera_core::commands::{Command, ScreenTarget};

const CONFIG: &str = "layouts:\n  - tall\n  - wide\n";

/// The position of the first log line equal to `line`.
fn position(log: &[String], line: &str) -> Option<usize> {
    log.iter().position(|entry| entry == line)
}

/// The position of the first frame request for `window`.
fn first_frame(log: &[String], window: u64) -> Option<usize> {
    log.iter()
        .position(|entry| entry.starts_with(&format!("geometry:{window}:")))
}

#[test]
fn a_window_placed_in_a_tile_is_unmaximized_before_its_frame() {
    let mut fx = fixture_off_plan(CONFIG);
    let mut log = fx.shared.take();
    log.extend(fx.tick());
    for window in [1, 2, 3] {
        let unmaximize = position(&log, &format!("unmaximize:{window}"))
            .unwrap_or_else(|| panic!("window {window} was tiled but not unmaximized: {log:?}"));
        let frame = first_frame(&log, window)
            .unwrap_or_else(|| panic!("window {window} got no tile frame: {log:?}"));
        assert!(
            unmaximize < frame,
            "the unmaximize must reach the window manager before the frame: {log:?}"
        );
    }
}

#[test]
fn a_tiled_window_the_user_maximizes_is_unmaximized_when_its_tile_is_requested_again() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    fx.shared.take();
    // The user maximizes window 1: the window manager gives it the output.
    let maximized = rect(0, 0, 1000, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = maximized;
    inventory.windows[0].client = maximized;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowFrameChanged {
            window: WindowId::new(1),
            frame: maximized,
        });
    let mut log = fx.tick();
    clock.advance(std::time::Duration::from_secs(1));
    log.extend(fx.tick());
    let unmaximize = position(&log, "unmaximize:1")
        .unwrap_or_else(|| panic!("the tile was requested without an unmaximize: {log:?}"));
    let frame = first_frame(&log, 1).expect("the tile is requested again");
    assert!(unmaximize < frame, "{log:?}");
}

#[test]
fn no_window_is_unmaximized_while_tiling_is_off() {
    let mut fx = fixture_off_plan("layouts:\n  - tall\ntiling-enabled: false\n");
    let mut log = fx.shared.take();
    for _ in 0..3 {
        log.extend(fx.tick());
    }
    assert_eq!(count(&log, "unmaximize:"), 0, "{log:?}");
}

#[test]
fn a_floating_window_is_never_unmaximized() {
    let mut fx = fixture_off_plan(CONFIG);
    // Window 1 is the active window: it turns floating before any tick.
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .map(drop)
        .unwrap();
    let mut log = fx.shared.take();
    for _ in 0..3 {
        log.extend(fx.tick());
    }
    assert_eq!(count(&log, "unmaximize:1"), 0, "{log:?}");
    assert!(first_frame(&log, 1).is_none(), "{log:?}");
    assert!(
        position(&log, "unmaximize:2").is_some(),
        "the window that stays tiled still is: {log:?}"
    );
}

/// Throws the active window (window 1) to the other output: a one-off frame
/// order the session sends whether or not the window is tiled.
fn throw_window_one(fx: &mut Fixture) -> Vec<String> {
    fx.shared.take();
    fx.handle(tessera_app::wiring::Input::Command(Command::ThrowScreen(
        ScreenTarget::Index(1),
    )))
    .map(drop)
    .unwrap();
    let mut log = fx.shared.take();
    log.extend(fx.tick());
    assert!(
        first_frame(&log, 1).is_some(),
        "the throw is a frame order for window 1: {log:?}"
    );
    log
}

#[test]
fn a_floating_window_thrown_to_another_output_keeps_its_state() {
    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .map(drop)
        .unwrap();
    let log = throw_window_one(&mut fx);
    assert_eq!(count(&log, "unmaximize:1"), 0, "{log:?}");
}

#[test]
fn a_window_thrown_while_tiling_is_off_keeps_its_state() {
    let mut fx = fixture("layouts:\n  - tall\ntiling-enabled: false\n");
    let log = throw_window_one(&mut fx);
    assert_eq!(count(&log, "unmaximize:"), 0, "{log:?}");
}

#[test]
fn a_tiled_window_thrown_to_another_output_is_unmaximized_before_its_new_tile() {
    let mut fx = fixture(CONFIG);
    let log = throw_window_one(&mut fx);
    // The throw itself is not a tile: it moves the window as it is.
    let throw = first_frame(&log, 1).unwrap();
    assert_ne!(
        log.get(throw.wrapping_sub(1)).map(String::as_str),
        Some("unmaximize:1"),
        "{log:?}"
    );
    // The tile it gets on the new output is preceded by the unmaximize.
    let unmaximize = position(&log, "unmaximize:1")
        .unwrap_or_else(|| panic!("the new tile came without an unmaximize: {log:?}"));
    assert!(
        log.get(unmaximize + 1)
            .is_some_and(|line| line.starts_with("geometry:1:")),
        "{log:?}"
    );
}

#[test]
fn a_window_on_another_workspace_is_never_unmaximized() {
    let mut inventory = snapshot();
    for window in &mut inventory.windows {
        window.frame = off_plan_frame();
        window.client = window.frame;
    }
    inventory.windows[2].membership = BackendWorkspaceId::new(1).into();
    let mut fx = fixture_with(CONFIG, Some(inventory));
    fx.every_window_goes_back();
    let mut log = fx.shared.take();
    log.extend(fx.tick());
    assert_eq!(count(&log, "unmaximize:3"), 0, "{log:?}");
    assert!(first_frame(&log, 3).is_none(), "{log:?}");
    assert!(
        position(&log, "unmaximize:1").is_some(),
        "a tiled window on the active workspace still is: {log:?}"
    );
}

/// A denied unmaximize is not a success: the refusal is reported and the
/// tile frame the denial would have ruined is held back, but one window's
/// refusal does not fail the tick.
#[test]
fn a_denied_unmaximize_is_reported_and_holds_the_frame_back() {
    let mut fx = fixture_off_plan(CONFIG);
    *fx.shared.faults.deny_unmaximize.lock().unwrap() = true;
    let handled = fx.session.handle(Input::Tick);
    handled.result.unwrap();
    let log = fx.shared.take();
    assert!(
        first_frame(&log, 1).is_none(),
        "a denied unmaximize must hold the frame back: {log:?}"
    );
    assert!(!handled.feedback.is_empty());
}

/// An explicitly unsupported unmaximize is tolerated: a backend that
/// cannot unmaximize has nothing to undo, so the frame is sent.
#[test]
fn an_unsupported_unmaximize_is_tolerated_and_sends_the_frame() {
    let mut fx = fixture_off_plan(CONFIG);
    *fx.shared.faults.unsupported_unmaximize.lock().unwrap() = true;
    let outcome = fx.session.handle(Input::Tick).result;
    assert!(
        outcome.is_ok(),
        "unsupported unmaximize must be tolerated: {outcome:?}"
    );
    let log = fx.shared.take();
    assert!(
        first_frame(&log, 1).is_some(),
        "a backend that cannot unmaximize proceeds to place the tile: {log:?}"
    );
}

/// The retired convention of returning `Err(UnsupportedOperation)` from
/// an operation method is treated as an operation failure, not tolerated.
#[test]
fn an_err_unsupported_operation_from_unmaximize_is_reported_as_failure() {
    let mut fx = fixture_off_plan(CONFIG);
    *fx.shared.faults.err_unsupported_unmaximize.lock().unwrap() = true;
    let error = fx.session.handle(Input::Tick).result.unwrap_err();
    assert_eq!(error.message_id(), message_ids::BACKEND_UNSUPPORTED);
    let log = fx.shared.take();
    assert!(
        first_frame(&log, 1).is_none(),
        "a failed unmaximize must hold the frame back: {log:?}"
    );
}
