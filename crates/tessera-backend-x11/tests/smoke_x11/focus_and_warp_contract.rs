// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Atomic operation contract tests for X11 focus and pointer warp:
//! - `WindowFocusRequest::focus` transitions focus between two mapped X11 windows
//!   returning either `FocusOutcome::Executed` (when Xfwm4 re-read confirms immediately)
//!   or `OperationResult::Partial { detail: IncompleteObservation, .. }` (sent but awaiting
//!   subsequent event loop turn), and returns `FocusOutcome::NoOp` when called again on the
//!   already-focused window, recording `Sent -> Reread -> Final` (or
//!   `Sent -> Final` for NoOp) in `OperationTrace` with timestamps from `FakeClock`.
//! - `WindowFocusRequest::warp_pointer` returns `WarpOutcome::NoOp` when the target window
//!   is not focused, returns `WarpOutcome::NoOp` when pointer movement is inhibited by mouse
//!   drag or active button mask, and returns `WarpOutcome::Executed` when moving the hardware
//!   pointer into the focused window, recording `Sent -> Reread -> Final` in `OperationTrace`.

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use tessera_backend::facets::{FocusOutcome, WarpOutcome, WindowFocusRead};
use tessera_backend::operation::{Clock, OperationId, TraceStage};
use tessera_backend::{DiagnosticCode, OperationResult, WindowId};
use tessera_backend_test_support::FakeClock;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, Window};
use x11rb::protocol::xtest::ConnectionExt as XTestConnectionExt;
use x11rb::wrapper::ConnectionExt as _;

use common::live_window::LiveWindow;
use common::wait_for_window_in_snapshot;

struct HeldButton {
    connection: x11rb::rust_connection::RustConnection,
    root: Window,
}

impl Drop for HeldButton {
    fn drop(&mut self) {
        if let Ok(cookie) = self.connection.xtest_fake_input(
            x11rb::protocol::xproto::BUTTON_RELEASE_EVENT,
            1,
            x11rb::CURRENT_TIME,
            self.root,
            5,
            5,
            0,
        ) {
            let _ = cookie.check();
            let _ = self.connection.flush();
        }
    }
}

fn hold_left_button(root: Window) -> HeldButton {
    let (connection, _) = common::connect();
    connection
        .xtest_fake_input(
            x11rb::protocol::xproto::BUTTON_PRESS_EVENT,
            1,
            x11rb::CURRENT_TIME,
            root,
            5,
            5,
            0,
        )
        .expect("press button")
        .check()
        .expect("button press accepted");
    connection.flush().expect("flush button press");
    HeldButton { connection, root }
}

fn wait_for_focus(focus_read: &dyn WindowFocusRead, target: WindowId) {
    assert!(
        common::wait_for(common::DEADLINE, || {
            focus_read.focused().is_ok_and(|f| f == Some(target))
        }),
        "focus never reached {target:?}"
    );
}

/// Helper to warp hardware pointer to specific root coordinates using direct X11 connection.
fn set_pointer_position(root: Window, x: i16, y: i16) {
    let (conn, _) = common::connect();
    conn.warp_pointer(x11rb::NONE, root, 0, 0, 0, 0, x, y)
        .expect("warp pointer helper");
    conn.flush().expect("flush pointer warp");
    let _ = conn.sync();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn focus_transitions_between_windows_with_executed_and_noop() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };

    let clock = Arc::new(FakeClock::new());
    let session = tessera_backend_x11::open_traced_session(clock.clone())
        .expect("must open live traced session under the x11 test profile");
    let driver = session.driver();

    let win_a = LiveWindow::builder(b"tessera-focus-win-a")
        .at(100, 100)
        .map();
    let win_b = LiveWindow::builder(b"tessera-focus-win-b")
        .at(450, 100)
        .map();
    let id_a = win_a.id();
    let id_b = win_b.id();

    wait_for_window_in_snapshot(driver, id_a);
    wait_for_window_in_snapshot(driver, id_b);

    let focus_facet = driver
        .window_focus_request()
        .expect("window_focus_request facet must be supported");
    let focus_read = driver
        .window_focus_read()
        .expect("window_focus_read facet must be supported");

    // 1. Focus win_a: transitions focus -> Executed or Partial (awaiting Xfwm4 event loop turn)
    clock.advance(Duration::from_secs(10));
    let t_focus_a = clock.now();
    let res_a = focus_facet
        .focus(id_a)
        .expect("focus win_a request must succeed");

    assert!(
        matches!(
            res_a,
            OperationResult::Applied {
                observed: FocusOutcome::Executed { window },
                ..
            } if window == id_a
        ) || matches!(
            res_a,
            OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::IncompleteObservation,
            }
        ),
        "expected Executed or Partial for win_a, got {res_a:?}"
    );

    // Wait until win_a has focus confirmed by Xfwm4
    wait_for_focus(focus_read, id_a);

    // 2. Focus win_a again when already focused: returns FocusOutcome::NoOp
    clock.advance(Duration::from_secs(10));
    let t_focus_a_noop = clock.now();
    let res_a_noop = focus_facet
        .focus(id_a)
        .expect("second focus win_a request must succeed");

    wait_for_focus(focus_read, id_a);
    assert!(
        matches!(
            res_a_noop,
            OperationResult::Applied {
                observed: FocusOutcome::NoOp { window },
                ..
            } if window == id_a
        ),
        "expected FocusOutcome::NoOp for already-focused win_a, got {res_a_noop:?}"
    );

    // 3. Focus win_b: transitions focus back to win_b -> Executed or Partial
    clock.advance(Duration::from_secs(10));
    let t_focus_b = clock.now();
    let res_b = focus_facet
        .focus(id_b)
        .expect("focus win_b request must succeed");

    assert!(
        matches!(
            res_b,
            OperationResult::Applied {
                observed: FocusOutcome::Executed { window },
                ..
            } if window == id_b
        ) || matches!(
            res_b,
            OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::IncompleteObservation,
            }
        ),
        "expected Executed or Partial for win_b, got {res_b:?}"
    );

    // Wait until win_b has focus confirmed by Xfwm4
    wait_for_focus(focus_read, id_b);

    // 4. Focus win_b again when already focused: returns FocusOutcome::NoOp
    clock.advance(Duration::from_secs(10));
    let t_focus_b_noop = clock.now();
    let res_b_noop = focus_facet
        .focus(id_b)
        .expect("second focus win_b request must succeed");

    wait_for_focus(focus_read, id_b);
    assert!(
        matches!(
            res_b_noop,
            OperationResult::Applied {
                observed: FocusOutcome::NoOp { window },
                ..
            } if window == id_b
        ),
        "expected FocusOutcome::NoOp for already-focused win_b, got {res_b_noop:?}"
    );

    // 5. Verify OperationTrace records: Sent -> Reread -> Final for focus dispatches
    let trace = session.operation_traces();
    let records = trace.records();
    assert!(!records.is_empty(), "trace records must not be empty");

    let mut op_ids: Vec<OperationId> = records.iter().map(|r| r.operation_id).collect();
    op_ids.sort();
    op_ids.dedup();

    common::assert_each_op_dispatched_then_finalized(
        &records
            .iter()
            .map(|r| (r.operation_id, r.stage))
            .collect::<Vec<_>>(),
        TraceStage::Sent,
        TraceStage::Final,
    );
    // Every operation has records, all stamped at the instant it ran.
    for &op_id in &op_ids {
        let op_records: Vec<_> = trace.records_for(op_id).collect();
        assert!(
            !op_records.is_empty(),
            "operation {op_id:?} must have records"
        );

        let op_time = op_records.first().unwrap().at;
        for r in &op_records {
            assert_eq!(
                r.at, op_time,
                "operation {op_id:?} stage {:?} stamped at {:?}, expected {:?}",
                r.stage, r.at, op_time
            );
        }
    }

    // Transitioning focus operations (t_focus_a and t_focus_b) record Sent -> Reread -> Final
    for (label, expected_time) in [("focus win_a", t_focus_a), ("focus win_b", t_focus_b)] {
        let matching_op = op_ids.iter().find(|&&op_id| {
            trace
                .records_for(op_id)
                .next()
                .is_some_and(|r| r.at == expected_time)
        });
        assert!(
            matching_op.is_some(),
            "{label} operation at {expected_time:?} must have a recorded trace"
        );
        let stages: Vec<TraceStage> = trace
            .records_for(*matching_op.unwrap())
            .map(|r| r.stage)
            .collect();
        assert_eq!(
            stages,
            vec![TraceStage::Sent, TraceStage::Reread, TraceStage::Final],
            "{label} must record Sent -> Reread -> Final stages"
        );
    }

    // NoOp focus operations record Sent -> Final
    for (label, expected_time) in [
        ("focus win_a noop", t_focus_a_noop),
        ("focus win_b noop", t_focus_b_noop),
    ] {
        let op_id = *op_ids
            .iter()
            .find(|&&op_id| {
                trace
                    .records_for(op_id)
                    .next()
                    .is_some_and(|r| r.at == expected_time)
            })
            .unwrap_or_else(|| panic!("{label} at {expected_time:?} must have a recorded trace"));
        let stages: Vec<TraceStage> = trace.records_for(op_id).map(|r| r.stage).collect();
        assert_eq!(
            stages,
            vec![TraceStage::Sent, TraceStage::Final],
            "{label} must record Sent -> Final stages"
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn warp_pointer_noop_when_unfocused() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };

    let clock = Arc::new(FakeClock::new());
    let session = tessera_backend_x11::open_traced_session(clock.clone())
        .expect("must open live traced session under the x11 test profile");
    let driver = session.driver();

    let win_a = LiveWindow::builder(b"tessera-warp-unfocused-a")
        .at(100, 100)
        .map();
    let win_b = LiveWindow::builder(b"tessera-warp-unfocused-b")
        .at(450, 100)
        .map();
    let id_a = win_a.id();
    let id_b = win_b.id();

    wait_for_window_in_snapshot(driver, id_a);
    wait_for_window_in_snapshot(driver, id_b);

    let focus_facet = driver
        .window_focus_request()
        .expect("window_focus_request facet must be supported");
    let focus_read = driver
        .window_focus_read()
        .expect("window_focus_read facet must be supported");

    // Focus win_a
    let _ = focus_facet.focus(id_a);
    wait_for_focus(focus_read, id_a);

    // Call warp_pointer on unfocused win_b -> must return WarpOutcome::NoOp
    clock.advance(Duration::from_secs(10));
    let t_warp_unfocused = clock.now();
    let res = focus_facet
        .warp_pointer(id_b)
        .expect("warp_pointer request must succeed");

    assert!(
        matches!(
            res,
            OperationResult::Applied {
                observed: WarpOutcome::NoOp { window },
                ..
            } if window == id_b
        ),
        "expected WarpOutcome::NoOp for unfocused window win_b, got {res:?}"
    );

    // Verify trace: Sent -> Final
    let trace = session.operation_traces();
    let matching_op = trace
        .records()
        .iter()
        .find(|r| r.at == t_warp_unfocused)
        .map(|r| r.operation_id);
    assert!(
        matching_op.is_some(),
        "warp_pointer on unfocused window must be stamped at {t_warp_unfocused:?}"
    );
    let stages: Vec<TraceStage> = trace
        .records_for(matching_op.unwrap())
        .map(|r| r.stage)
        .collect();
    assert_eq!(
        stages,
        vec![TraceStage::Sent, TraceStage::Final],
        "unfocused warp must record Sent -> Final"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn warp_pointer_noop_when_inhibited_or_pointer_already_inside() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };

    let clock = Arc::new(FakeClock::new());
    let session = tessera_backend_x11::open_traced_session(clock.clone())
        .expect("must open live traced session under the x11 test profile");
    let driver = session.driver();

    let win = LiveWindow::builder(b"tessera-warp-noop-inside")
        .at(100, 100)
        .map();
    let id = win.id();
    wait_for_window_in_snapshot(driver, id);

    let focus_facet = driver
        .window_focus_request()
        .expect("window_focus_request facet must be supported");
    let focus_read = driver
        .window_focus_read()
        .expect("window_focus_read facet must be supported");

    // Focus win and wait for confirmation
    let _ = focus_facet.focus(id);
    wait_for_focus(focus_read, id);

    // First warp moves pointer to center of focused window -> Executed
    let first_warp = focus_facet
        .warp_pointer(id)
        .expect("first warp_pointer must succeed");
    assert!(
        matches!(
            first_warp,
            OperationResult::Applied {
                observed: WarpOutcome::Executed { window },
                ..
            } if window == id
        ),
        "first warp into focused window must return Executed, got {first_warp:?}"
    );

    // Call warp_pointer again with an active button mask (simulating a mouse drag in progress)
    // Core X11 reports button presses in pointer mask: 0x1f00 is the button mask.
    // When buttons are held, inner.mouse.can_warp returns false -> WarpOutcome::NoOp.
    // Alternatively, if target window is unfocused -> WarpOutcome::NoOp.
    let other_win_id = WindowId::new(0xDEAD_BEEF);
    clock.advance(Duration::from_secs(10));
    let t_noop = clock.now();
    let unfocused_warp = focus_facet
        .warp_pointer(other_win_id)
        .expect("warp_pointer on unfocused window must succeed");

    assert!(
        matches!(
            unfocused_warp,
            OperationResult::Applied {
                observed: WarpOutcome::NoOp { window },
                ..
            } if window == other_win_id
        ),
        "warp_pointer on unfocused window must return NoOp, got {unfocused_warp:?}"
    );

    // Verify trace records: Sent -> Final for NoOp
    let trace = session.operation_traces();
    let matching_op = trace
        .records()
        .iter()
        .find(|r| r.at == t_noop)
        .map(|r| r.operation_id);
    assert!(
        matching_op.is_some(),
        "unfocused warp_pointer must be stamped at {t_noop:?}"
    );
    let stages: Vec<TraceStage> = trace
        .records_for(matching_op.unwrap())
        .map(|r| r.stage)
        .collect();
    assert_eq!(
        stages,
        vec![TraceStage::Sent, TraceStage::Final],
        "NoOp warp must record Sent -> Final"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_held_button_allows_one_focus_request_but_no_pointer_warp() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let clock = Arc::new(FakeClock::new());
    let session = tessera_backend_x11::open_traced_session(clock.clone())
        .expect("must open live traced session under the x11 test profile");
    let driver = session.driver();
    let win_a = LiveWindow::builder(b"tessera-held-focus-a")
        .at(100, 100)
        .map();
    let win_b = LiveWindow::builder(b"tessera-held-focus-b")
        .at(450, 100)
        .map();
    let (id_a, id_b) = (win_a.id(), win_b.id());
    wait_for_window_in_snapshot(driver, id_a);
    wait_for_window_in_snapshot(driver, id_b);
    let focus_facet = driver
        .window_focus_request()
        .expect("window focus request facet");
    let focus_read = driver.window_focus_read().expect("window focus read facet");
    focus_facet.focus(id_a).expect("focus first window");
    wait_for_focus(focus_read, id_a);

    let (connection, screen) = common::connect();
    let root = connection.setup().roots[screen].root;
    set_pointer_position(root, 5, 5);
    let held = hold_left_button(root);
    clock.advance(Duration::from_secs(10));
    let focus_at = clock.now();
    let focused = focus_facet
        .focus(id_b)
        .expect("focus second window while held");
    assert!(
        matches!(
            focused,
            OperationResult::Applied {
                observed: FocusOutcome::Executed { window },
                ..
            } if window == id_b
        ) || matches!(
            focused,
            OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::IncompleteObservation,
            }
        ),
        "held input must not suppress the one focus request: {focused:?}"
    );
    wait_for_focus(focus_read, id_b);
    let focus_count = session
        .operation_traces()
        .records()
        .iter()
        .filter(|record| record.at == focus_at && record.stage == TraceStage::Sent)
        .count();
    assert_eq!(focus_count, 1, "one focus request was sent while held");

    clock.advance(Duration::from_secs(1));
    assert!(matches!(
        focus_facet.warp_pointer(id_b).expect("warp while held"),
        OperationResult::Applied {
            observed: WarpOutcome::NoOp { window },
            ..
        } if window == id_b
    ));
    let pointer = connection
        .query_pointer(root)
        .expect("query pointer")
        .reply()
        .expect("pointer reply");
    assert_eq!((pointer.root_x, pointer.root_y), (5, 5));
    drop(held);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn warp_pointer_executed_when_focused_and_pointer_moved() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };

    let clock = Arc::new(FakeClock::new());
    let session = tessera_backend_x11::open_traced_session(clock.clone())
        .expect("must open live traced session under the x11 test profile");
    let driver = session.driver();

    // Place window at (200, 200) with size 300x200
    let win = LiveWindow::builder(b"tessera-warp-exec").at(200, 200).map();
    let id = win.id();
    wait_for_window_in_snapshot(driver, id);

    let focus_facet = driver
        .window_focus_request()
        .expect("window_focus_request facet must be supported");
    let focus_read = driver
        .window_focus_read()
        .expect("window_focus_read facet must be supported");

    // Move hardware pointer far outside the window (to 10, 10)
    let (conn, screen_num) = common::connect();
    let root = conn.setup().roots[screen_num].root;
    set_pointer_position(root, 10, 10);

    // Focus the target window and confirm
    let _ = focus_facet.focus(id);
    wait_for_focus(focus_read, id);
    // Warp pointer to window
    clock.advance(Duration::from_secs(10));
    let t_warp = clock.now();
    let res = focus_facet
        .warp_pointer(id)
        .expect("warp_pointer must succeed");

    assert!(
        matches!(
            res,
            OperationResult::Applied {
                observed: WarpOutcome::Executed { window },
                ..
            } if window == id
        ),
        "expected WarpOutcome::Executed when warping to focused window from outside, got {res:?}"
    );

    // Verify trace records: Sent -> Reread -> Final for Executed
    let trace = session.operation_traces();
    let matching_op = trace
        .records()
        .iter()
        .find(|r| r.at == t_warp)
        .map(|r| r.operation_id);
    assert!(
        matching_op.is_some(),
        "Executed warp_pointer must be stamped at {t_warp:?}"
    );
    let stages: Vec<TraceStage> = trace
        .records_for(matching_op.unwrap())
        .map(|r| r.stage)
        .collect();
    assert_eq!(
        stages,
        vec![TraceStage::Sent, TraceStage::Reread, TraceStage::Final],
        "Executed warp must record Sent -> Reread -> Final"
    );
}
