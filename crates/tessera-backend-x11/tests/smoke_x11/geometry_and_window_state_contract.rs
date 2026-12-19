// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Atomic operation contract tests for X11 geometry & window state:
//! - `GeometryRequest::request` moves/resizes a mapped normal X11 window on Xfwm4,
//!   returns `OperationResult::PendingConfirmation` on its first read, then
//!   `OperationResult::Applied` with confirmed geometry, and records
//!   `Sent -> Final` in `OperationTrace` with an injected `FakeClock`.
//! - `WindowMaximize::maximize_window`, `WindowMaximize::unmaximize`, and
//!   `WindowMinimize::minimize_window` return `Executed` (or `Partial` pending
//!   EWMH/ICCCM observation) on state change and `NoOp` when already in the
//!   requested state, recording deterministic `OperationTrace` pairs.

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use tessera_backend::facets::{GeometryOutcome, GeometryStatus, RequestStatus, WindowStateOutcome};
use tessera_backend::operation::{Clock, OperationId, OperationResult, TraceStage};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    Atom, AtomEnum, ClientMessageEvent, ConnectionExt, EventMask, PropMode, Window,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use common::live_window::{LiveWindow, intern, wm_state};
use common::wait_for_window_in_snapshot;

fn wait_for_state(
    connection: &RustConnection,
    window: Window,
    expected_atom: Atom,
    present: bool,
) -> bool {
    common::wait_for(common::DEADLINE, || {
        wm_state(connection, window).contains(&expected_atom) == present
    })
}

/// Asks xfwm4 for one `_NET_WM_STATE` change of the fixture, as a client does.
fn request_wm_state(fixture: &LiveWindow, action: u32, atom: Atom) {
    let message = ClientMessageEvent::new(
        32,
        fixture.window,
        intern(&fixture.connection, "_NET_WM_STATE"),
        [action, atom, 0, 1, 0],
    );
    fixture
        .connection
        .send_event(
            false,
            fixture.root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            message,
        )
        .expect("send _NET_WM_STATE");
    fixture.connection.flush().expect("flush _NET_WM_STATE");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_geometry_request_moves_window_and_records_traces() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };

    let clock = Arc::new(FakeClock::new());
    let session = tessera_backend_x11::open_traced_session(clock.clone())
        .expect("must open live traced session under the x11 test profile");
    let driver = session.driver();

    let fixture = LiveWindow::builder(b"tessera-geom-request-contract").map();
    let window_id = fixture.id();
    wait_for_window_in_snapshot(driver, window_id);

    let geom_facet = driver.geometry_request().expect("geometry_request facet");

    // Advance clock before geometry request
    clock.advance(Duration::from_secs(10));
    let t_geom = clock.now();

    let target = Rect::new(200, 200, 400, 300).expect("valid rect");
    let result = geom_facet
        .request(window_id, target)
        .expect("geometry request must succeed");

    // The request does not wait for the window manager: it is pending, with
    // the deadline the settle reads the frame at.
    assert!(
        matches!(
            result,
            OperationResult::PendingConfirmation { deadline, .. } if deadline > t_geom
        ),
        "geometry request must return PendingConfirmation on its first read, got {result:?}"
    );
    // The confirmation is the later drain's re-read of the frame.
    let outcome = common::wait_until(
        "GeometryReconciled for the requested frame",
        common::DEADLINE,
        || {
            driver
                .events()
                .expect("events")
                .into_iter()
                .find_map(|event| match event {
                    tessera_backend::BackendEvent::GeometryReconciled(outcome)
                        if outcome.window == window_id =>
                    {
                        Some(outcome)
                    }
                    _ => None,
                })
        },
        Option::is_some,
    )
    .expect("reconciled outcome");
    assert_eq!(outcome.requested, target);
    assert_eq!(outcome.effective, target);
    assert_eq!(outcome.status, GeometryStatus::Applied);

    // Advance clock again and repeat request with identical target.
    // Because the window's geometry is already satisfied, this takes the early-return
    // branch in geometry_controller.rs and stamps the result with clock.now().
    clock.advance(Duration::from_secs(5));
    let t_satisfied = clock.now();
    let satisfied_result = geom_facet
        .request(window_id, target)
        .expect("repeated geometry request must succeed");
    assert!(
        matches!(
            satisfied_result,
            OperationResult::Applied {
                observed: GeometryOutcome {
                    window,
                    requested,
                    effective,
                    status: GeometryStatus::Applied,
                    ..
                },
                at,
            } if window == window_id && requested == target && effective == target && at == t_satisfied
        ),
        "satisfied geometry request must return OperationResult::Applied stamped with clock.now(), got {satisfied_result:?}"
    );

    // Verify trace records: Sent -> Final stamped with FakeClock instant
    let trace = session.operation_traces();
    let records = trace.records();
    assert!(
        !records.is_empty(),
        "trace must have recorded operations for geometry request"
    );

    let mut op_ids: Vec<OperationId> = records.iter().map(|r| r.operation_id).collect();
    op_ids.sort();
    op_ids.dedup();

    assert_eq!(
        op_ids.len(),
        2,
        "trace must record both geometry requests (dispatched and satisfied)"
    );
    let expected_times = [t_geom, t_satisfied];
    for (&op_id, &expected_t) in op_ids.iter().zip(&expected_times) {
        let op_records: Vec<_> = trace.records_for(op_id).collect();
        assert!(!op_records.is_empty(), "op {op_id:?} has records");
        assert_eq!(
            op_records.first().unwrap().stage,
            TraceStage::Sent,
            "op {op_id:?} must start with Sent"
        );
        assert_eq!(
            op_records.last().unwrap().stage,
            TraceStage::Final,
            "op {op_id:?} must end with Final"
        );
        for r in &op_records {
            assert_eq!(
                r.at, expected_t,
                "op {op_id:?} record stage {:?} stamped at {:?}, expected {:?}",
                r.stage, r.at, expected_t
            );
        }
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_window_maximize_and_unmaximize_executed_and_noop_contract() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };

    let clock = Arc::new(FakeClock::new());
    let session = tessera_backend_x11::open_traced_session(clock.clone())
        .expect("must open live traced session under the x11 test profile");
    let driver = session.driver();

    let fixture = LiveWindow::builder(b"tessera-maximize-unmaximize-contract").map();
    let window_id = fixture.id();
    wait_for_window_in_snapshot(driver, window_id);

    let max_facet = driver.window_maximize().expect("window_maximize facet");

    let horz = intern(&fixture.connection, "_NET_WM_STATE_MAXIMIZED_HORZ");
    let vert = intern(&fixture.connection, "_NET_WM_STATE_MAXIMIZED_VERT");

    // Ensure window starts not maximized (fixture created as regular window)
    let states = wm_state(&fixture.connection, fixture.window);
    assert!(
        !states.contains(&horz) && !states.contains(&vert),
        "fixture window must start unmaximized"
    );

    // 1. Initial unmaximize on an already-unmaximized window -> NoOp
    clock.advance(Duration::from_secs(10));
    let t_unmax_noop1 = clock.now();
    let res_unmax_noop = max_facet
        .unmaximize(window_id)
        .expect("unmaximize must not error");
    assert!(
        matches!(
            res_unmax_noop,
            OperationResult::Applied {
                observed: WindowStateOutcome {
                    window,
                    status: RequestStatus::NoOp,
                },
                ..
            } if window == window_id
        ),
        "unmaximize on unmaximized window must return Applied(NoOp), got {res_unmax_noop:?}"
    );

    // 2. Maximize unmaximized window -> Executed (or Partial before EWMH event)
    clock.advance(Duration::from_secs(10));
    let t_max_exec = clock.now();
    let res_max = max_facet
        .maximize_window(window_id)
        .expect("maximize_window must not error");
    assert!(
        matches!(
            res_max,
            OperationResult::Applied {
                observed: WindowStateOutcome {
                    window,
                    status: RequestStatus::Executed,
                },
                ..
            } if window == window_id
        ) || matches!(res_max, OperationResult::Partial { .. }),
        "maximize on unmaximized window must return Executed or Partial, got {res_max:?}"
    );

    // Wait for Xfwm4 to set both maximized states
    assert!(
        wait_for_state(&fixture.connection, fixture.window, horz, true)
            && wait_for_state(&fixture.connection, fixture.window, vert, true),
        "Xfwm4 must set both maximized states"
    );

    // 3. Maximize already-maximized window -> NoOp
    clock.advance(Duration::from_secs(10));
    let t_max_noop = clock.now();
    let res_max_noop = max_facet
        .maximize_window(window_id)
        .expect("re-maximizing must not error");
    assert!(
        matches!(
            res_max_noop,
            OperationResult::Applied {
                observed: WindowStateOutcome {
                    window,
                    status: RequestStatus::NoOp,
                },
                ..
            } if window == window_id
        ),
        "maximize on already-maximized window must return Applied(NoOp), got {res_max_noop:?}"
    );

    // 4. Unmaximize maximized window -> Executed (or Partial before EWMH event)
    clock.advance(Duration::from_secs(10));
    let t_unmax_exec = clock.now();
    let res_unmax = max_facet
        .unmaximize(window_id)
        .expect("unmaximize must not error");
    assert!(
        matches!(
            res_unmax,
            OperationResult::Applied {
                observed: WindowStateOutcome {
                    window,
                    status: RequestStatus::Executed,
                },
                ..
            } if window == window_id
        ) || matches!(res_unmax, OperationResult::Partial { .. }),
        "unmaximize on maximized window must return Executed or Partial, got {res_unmax:?}"
    );

    // Wait for Xfwm4 to clear both maximized states
    assert!(
        wait_for_state(&fixture.connection, fixture.window, horz, false)
            && wait_for_state(&fixture.connection, fixture.window, vert, false),
        "Xfwm4 must clear both maximized states"
    );

    // 5. Unmaximize already-unmaximized window again -> NoOp
    clock.advance(Duration::from_secs(10));
    let t_unmax_noop2 = clock.now();
    let res_unmax_noop2 = max_facet
        .unmaximize(window_id)
        .expect("re-unmaximizing must not error");
    assert!(
        matches!(
            res_unmax_noop2,
            OperationResult::Applied {
                observed: WindowStateOutcome {
                    window,
                    status: RequestStatus::NoOp,
                },
                ..
            } if window == window_id
        ),
        "unmaximize on already-unmaximized window must return Applied(NoOp), got {res_unmax_noop2:?}"
    );

    // Verify deterministic OperationTrace records for all 5 operations
    let trace = session.operation_traces();
    let records = trace.records();
    let mut op_ids: Vec<OperationId> = records.iter().map(|r| r.operation_id).collect();
    op_ids.sort();
    op_ids.dedup();

    assert_eq!(
        op_ids.len(),
        5,
        "must have recorded traces for exactly 5 operations"
    );

    for &op_id in &op_ids {
        let op_records: Vec<_> = trace.records_for(op_id).collect();
        assert_eq!(
            op_records.first().unwrap().stage,
            TraceStage::Sent,
            "op {op_id:?} must start with Sent"
        );
        assert_eq!(
            op_records.last().unwrap().stage,
            TraceStage::Final,
            "op {op_id:?} must end with Final"
        );
    }

    // Verify clock stamps for each operation
    for expected_time in [
        t_unmax_noop1,
        t_max_exec,
        t_max_noop,
        t_unmax_exec,
        t_unmax_noop2,
    ] {
        let matched = op_ids.iter().any(|&op_id| {
            trace
                .records_for(op_id)
                .next()
                .is_some_and(|r| r.at == expected_time)
        });
        assert!(
            matched,
            "operation at {expected_time:?} must have recorded a trace record"
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_window_minimize_executed_and_noop_contract() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };

    let clock = Arc::new(FakeClock::new());
    let session = tessera_backend_x11::open_traced_session(clock.clone())
        .expect("must open live traced session under the x11 test profile");
    let driver = session.driver();

    let fixture = LiveWindow::builder(b"tessera-minimize-contract").map();
    let window_id = fixture.id();
    wait_for_window_in_snapshot(driver, window_id);

    let min_facet = driver.window_minimize().expect("window_minimize facet");

    // 1. First minimize on normal un-iconified window -> Executed (or Partial)
    clock.advance(Duration::from_secs(10));
    let t_min_exec = clock.now();
    let res_min = min_facet
        .minimize_window(window_id)
        .expect("minimize_window must not error");
    assert!(
        matches!(
            res_min,
            OperationResult::Applied {
                observed: WindowStateOutcome {
                    window,
                    status: RequestStatus::Executed,
                },
                ..
            } if window == window_id
        ) || matches!(res_min, OperationResult::Partial { .. }),
        "minimize on normal window must return Executed or Partial, got {res_min:?}"
    );

    // Wait for Xfwm4 to iconify the window in session snapshot
    common::wait_until(
        "Xfwm4 to iconify the fixture window",
        common::DEADLINE,
        || {
            let _ = driver.tick();
            driver.snapshot().is_ok_and(|s| {
                s.window(window_id)
                    .is_some_and(|info| info.state.iconic.is_known_true())
            })
        },
        |iconified| *iconified,
    );

    // 2. Second minimize on already-iconic window -> NoOp
    clock.advance(Duration::from_secs(10));
    let t_min_noop = clock.now();
    let res_min_noop = min_facet
        .minimize_window(window_id)
        .expect("re-minimizing must not error");
    assert!(
        matches!(
            res_min_noop,
            OperationResult::Applied {
                observed: WindowStateOutcome {
                    window,
                    status: RequestStatus::NoOp,
                },
                ..
            } if window == window_id
        ),
        "minimize on iconic window must return Applied(NoOp), got {res_min_noop:?}"
    );

    // Verify trace records for both operations
    let trace = session.operation_traces();
    let records = trace.records();
    let mut op_ids: Vec<OperationId> = records.iter().map(|r| r.operation_id).collect();
    op_ids.sort();
    op_ids.dedup();

    assert_eq!(
        op_ids.len(),
        2,
        "must have recorded traces for exactly 2 operations"
    );

    for &op_id in &op_ids {
        let op_records: Vec<_> = trace.records_for(op_id).collect();
        assert_eq!(
            op_records.first().unwrap().stage,
            TraceStage::Sent,
            "op {op_id:?} must start with Sent"
        );
        assert_eq!(
            op_records.last().unwrap().stage,
            TraceStage::Final,
            "op {op_id:?} must end with Final"
        );
    }

    // Verify clock stamps
    for expected_time in [t_min_exec, t_min_noop] {
        let matched = op_ids.iter().any(|&op_id| {
            trace
                .records_for(op_id)
                .next()
                .is_some_and(|r| r.at == expected_time)
        });
        assert!(
            matched,
            "operation at {expected_time:?} must have recorded a trace record"
        );
    }
}

/// Xfwm4 4.20.0 reads an ADD of both atoms on a window maximized in one
/// direction as a request to leave the maximized state: `FLAG_TEST` returns
/// the masked bits (`client.h:214`), so `netwm.c:417-430` seeds `mode` with
/// the direction the window already has, completes it to both, and
/// `clientNewMaxState` fully de-maximizes (`client.c:3229-3246`).
/// `maximize_window` must still leave both directions set.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_maximize_window_completes_a_window_maximized_in_one_direction() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };

    let session = tessera_backend_x11::open_traced_session(Arc::new(FakeClock::new()))
        .expect("must open live traced session under the x11 test profile");
    let driver = session.driver();
    let max_facet = driver.window_maximize().expect("window_maximize facet");

    for (present_name, missing_name) in [
        (
            "_NET_WM_STATE_MAXIMIZED_HORZ",
            "_NET_WM_STATE_MAXIMIZED_VERT",
        ),
        (
            "_NET_WM_STATE_MAXIMIZED_VERT",
            "_NET_WM_STATE_MAXIMIZED_HORZ",
        ),
    ] {
        let fixture = LiveWindow::builder(b"tessera-half-maximized-contract").map();
        let window_id = fixture.id();
        wait_for_window_in_snapshot(driver, window_id);
        let present = intern(&fixture.connection, present_name);
        let missing = intern(&fixture.connection, missing_name);

        request_wm_state(&fixture, 1, present);
        assert!(
            wait_for_state(&fixture.connection, fixture.window, present, true),
            "Xfwm4 must maximize the fixture in the {present_name} direction"
        );
        assert!(
            !wm_state(&fixture.connection, fixture.window).contains(&missing),
            "the fixture must start maximized in one direction only"
        );

        let result = max_facet
            .maximize_window(window_id)
            .expect("maximize_window must not error");
        assert!(
            !matches!(
                result,
                OperationResult::Applied {
                    observed: WindowStateOutcome {
                        status: RequestStatus::NoOp,
                        ..
                    },
                    ..
                }
            ),
            "a window maximized in one direction still has {missing_name} to maximize, got {result:?}"
        );

        common::wait_until(
            &format!("Xfwm4 to maximize {missing_name} of a window already in {present_name}"),
            common::DEADLINE,
            || wm_state(&fixture.connection, fixture.window),
            |states| states.contains(&present) && states.contains(&missing),
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_property_change_while_geometry_is_in_flight_preserves_reconciled_outcome() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };

    let clock = Arc::new(FakeClock::new());
    let session = tessera_backend_x11::open_traced_session(clock)
        .expect("must open live traced session under the x11 test profile");
    let driver = session.driver();

    let fixture = LiveWindow::builder(b"tessera-property-inflight-reconcile").map();
    let window_id = fixture.id();
    wait_for_window_in_snapshot(driver, window_id);
    let _ = driver.events().expect("initial drain to populate observed");
    let submit_facet = driver.geometry_submit().expect("geometry_submit facet");
    let target = Rect::new(180, 160, 480, 360).expect("valid target");

    submit_facet
        .submit(window_id, target)
        .expect("async geometry submit");

    // Before the settle deadline fires or the window manager's event loop catches up,
    // the fixture client updates one of its own properties (simulating unmaximize
    // or title/hints update while the resize request is in flight).
    fixture
        .connection
        .change_property8(
            PropMode::REPLACE,
            fixture.window,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            b"tessera-property-updated-mid-request",
        )
        .expect("change property");
    fixture.connection.flush().expect("flush property change");

    // The in-flight request must NOT be wiped by PropertyNotify; it must resolve
    // to a GeometryReconciled event for this window.
    let mut observed_outcome = None;
    common::wait_until(
        "GeometryReconciled for the fixture window despite mid-flight PropertyNotify",
        common::DEADLINE,
        || {
            if let Ok(events) = driver.events() {
                for event in events {
                    if let tessera_backend::BackendEvent::GeometryReconciled(outcome) = event
                        && outcome.window == window_id
                    {
                        observed_outcome = Some(outcome);
                        return true;
                    }
                }
            }
            observed_outcome.is_some()
        },
        |ready| *ready,
    );

    let outcome = observed_outcome.expect("GeometryReconciled outcome was delivered");
    assert_eq!(outcome.requested, target);
}
