// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Atomic operation contract tests for X11 decorations:
//! `DecorationFacet::set_decorations` (`Hidden` -> `Hidden` NoOp -> `Restored` -> `Restored` NoOp)
//! and `restore_all` return confirmed `OperationResult::Applied` outcomes and record
//! `OperationTrace` entries under `FakeClock`. One test holds one scenario.

use crate::common;

use std::sync::Arc;
use std::sync::MutexGuard;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tessera_backend::facets::{DecorationFacet, DecorationOutcome, Decorations};
use tessera_backend::operation::{Clock, TraceStage};
use tessera_backend::{BackendError, DiagnosticCode, OperationResult, WindowId};
use tessera_backend_test_support::FakeClock;
use tessera_backend_x11::TracedSession;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, PropMode};
use x11rb::wrapper::ConnectionExt as _;

use common::live_window::LiveWindow;
use common::wait_for_window_in_snapshot;

type Settled = Result<OperationResult<DecorationOutcome>, BackendError>;

/// Asks again while the adapter answers `Partial` (the frame is not there
/// yet), as the application does on its next tick. The fake clock does not
/// move meanwhile, so every answer carries the instant of the ask.
fn settled(mut ask: impl FnMut() -> Settled) -> Settled {
    let deadline = Instant::now() + common::DEADLINE;
    loop {
        let result = ask();
        if !matches!(result, Ok(OperationResult::Partial { .. })) || Instant::now() >= deadline {
            return result;
        }
        std::thread::sleep(common::POLL);
    }
}

/// The outcome of an `Applied` answer stamped at `at`; panics on any other answer.
fn applied_at(result: &OperationResult<DecorationOutcome>, at: Instant) -> &DecorationOutcome {
    match result {
        OperationResult::Applied {
            observed,
            at: stamped,
        } if *stamped == at => observed,
        other => panic!("expected Applied at {at:?}, got {other:?}"),
    }
}

/// A live window under a traced session whose clock the test moves.
struct Scene {
    // Field order is drop order: the window goes before the session and the lock.
    fixture: LiveWindow,
    session: TracedSession,
    clock: Arc<FakeClock>,
    _live: MutexGuard<'static, ()>,
}

impl Scene {
    fn open(title: &[u8]) -> Option<Self> {
        let live = common::live_or_unrun()?;
        let clock = Arc::new(FakeClock::new());
        let session = tessera_backend_x11::open_traced_session(clock.clone())
            .expect("must open live traced session under the x11 test profile");
        let fixture = LiveWindow::builder(title).map();
        wait_for_window_in_snapshot(session.driver(), fixture.id());
        Some(Self {
            fixture,
            session,
            clock,
            _live: live,
        })
    }

    fn window(&self) -> WindowId {
        self.fixture.id()
    }

    fn facet(&self) -> &dyn DecorationFacet {
        self.session
            .driver()
            .decorations()
            .expect("decorations facet")
    }

    /// Moves the fake clock on and returns the instant of the next ask.
    fn next_instant(&self) -> Instant {
        self.clock.advance(Duration::from_secs(10));
        self.clock.now()
    }

    fn set_settled(&self, decorations: Decorations) -> Settled {
        settled(|| self.facet().set_decorations(self.window(), decorations))
    }

    fn restore_all_settled(&self) -> Settled {
        settled(|| {
            let mut results = self.facet().restore_all(&[self.window()]);
            assert_eq!(results.len(), 1);
            results.remove(0)
        })
    }

    fn hide(&self) {
        self.next_instant();
        self.set_settled(Decorations::Hidden)
            .expect("hiding the fixture must succeed");
    }

    fn hide_then_restore(&self) {
        self.hide();
        self.next_instant();
        self.set_settled(Decorations::Restored)
            .expect("restoring the fixture must succeed");
    }

    /// Runs hide, hide (no-op), restore, restore (no-op), hide, `restore_all`
    /// and `restore_all` (no-op), each at its own clock instant, and returns
    /// those instants in order.
    fn run_every_operation(&self) -> Vec<Instant> {
        let mut instants = Vec::new();
        for decorations in [
            Decorations::Hidden,
            Decorations::Hidden,
            Decorations::Restored,
            Decorations::Restored,
            Decorations::Hidden,
        ] {
            instants.push(self.next_instant());
            self.set_settled(decorations)
                .expect("every decoration request must succeed");
        }
        for _ in 0..2 {
            instants.push(self.next_instant());
            self.restore_all_settled()
                .expect("restore_all must succeed");
        }
        instants
    }
}

fn assert_hidden(outcome: &DecorationOutcome, window: WindowId) {
    assert!(
        matches!(
            outcome,
            DecorationOutcome::Executed { window: w, decorations: Decorations::Hidden }
                | DecorationOutcome::NoOp { window: w, decorations: Decorations::Hidden }
                if *w == window
        ),
        "expected Hidden once xfwm4 reports the frame gone, got {outcome:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn first_hide_reports_hidden() {
    let Some(scene) = Scene::open(b"tessera-decor-first-hide") else {
        return;
    };

    let at = scene.next_instant();
    let result = scene
        .set_settled(Decorations::Hidden)
        .expect("first hide must succeed");

    // The first answer may be `Partial`, and the ask that follows the frame is already hidden.
    assert_hidden(applied_at(&result, at), scene.window());
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn second_hide_is_noop() {
    let Some(scene) = Scene::open(b"tessera-decor-second-hide") else {
        return;
    };
    scene.hide();

    let at = scene.next_instant();
    let result = scene
        .facet()
        .set_decorations(scene.window(), Decorations::Hidden)
        .expect("second hide must succeed");

    assert_eq!(
        *applied_at(&result, at),
        DecorationOutcome::NoOp {
            window: scene.window(),
            decorations: Decorations::Hidden,
        }
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn first_restore_executes() {
    let Some(scene) = Scene::open(b"tessera-decor-first-restore") else {
        return;
    };
    scene.hide();

    let at = scene.next_instant();
    let result = scene
        .set_settled(Decorations::Restored)
        .expect("first restore must succeed");

    assert_eq!(
        *applied_at(&result, at),
        DecorationOutcome::Executed {
            window: scene.window(),
            decorations: Decorations::Restored,
        }
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn second_restore_is_noop() {
    let Some(scene) = Scene::open(b"tessera-decor-second-restore") else {
        return;
    };
    scene.hide_then_restore();

    let at = scene.next_instant();
    let result = scene
        .facet()
        .set_decorations(scene.window(), Decorations::Restored)
        .expect("second restore must succeed");

    assert_eq!(
        *applied_at(&result, at),
        DecorationOutcome::NoOp {
            window: scene.window(),
            decorations: Decorations::Restored,
        }
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn restore_all_restores_a_hidden_window() {
    let Some(scene) = Scene::open(b"tessera-decor-restore-all") else {
        return;
    };
    scene.hide();

    let at = scene.next_instant();
    let result = scene
        .restore_all_settled()
        .expect("restore_all for hidden window must succeed");

    assert_eq!(
        *applied_at(&result, at),
        DecorationOutcome::Executed {
            window: scene.window(),
            decorations: Decorations::Restored,
        }
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn restore_all_on_a_restored_window_is_noop() {
    let Some(scene) = Scene::open(b"tessera-decor-restore-all-noop") else {
        return;
    };
    scene.hide_then_restore();

    let at = scene.next_instant();
    let mut results = scene.facet().restore_all(&[scene.window()]);
    assert_eq!(results.len(), 1);
    let result = results
        .remove(0)
        .expect("restore_all for already restored window must succeed");

    assert_eq!(
        *applied_at(&result, at),
        DecorationOutcome::NoOp {
            window: scene.window(),
            decorations: Decorations::Restored,
        }
    );
}

/// A hide is a request until xfwm4 reports the frame gone: while a client
/// keeps `_NET_FRAME_EXTENTS` non-zero the frame is not observed away, and the
/// result must not be `Applied`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hide_without_observed_frame_removal_is_not_applied() {
    let Some(scene) = Scene::open(b"tessera-decor-unconfirmed") else {
        return;
    };

    let (connection, _) = common::connect();
    let extents = connection
        .intern_atom(false, b"_NET_FRAME_EXTENTS")
        .expect("intern request")
        .reply()
        .expect("intern reply")
        .atom;
    let window = scene.fixture.window;
    let stop = Arc::new(AtomicBool::new(false));
    let spammer = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let _ = connection.change_property32(
                    PropMode::REPLACE,
                    window,
                    extents,
                    AtomEnum::CARDINAL,
                    &[4, 4, 24, 4],
                );
                let _ = connection.flush();
            }
        })
    };

    // The spammer races xfwm4's own write of zero extents, so one attempt can
    // observe a zero between two spammed writes on a loaded host. A hide that
    // never reports its frame gone is `Applied` on every attempt.
    let mut res = Err(BackendError::protocol(
        tessera_backend::BackendOperation::WindowMove,
        "no attempt ran",
    ));
    for _ in 0..5 {
        res = scene
            .facet()
            .set_decorations(scene.window(), Decorations::Hidden);
        let unconfirmed = matches!(res, Ok(OperationResult::Partial { .. }));
        // Put the window back so the next attempt, or a failure, leaves no
        // hidden fixture behind.
        let _ = scene
            .facet()
            .set_decorations(scene.window(), Decorations::Restored);
        if unconfirmed {
            break;
        }
    }

    stop.store(true, Ordering::Relaxed);
    spammer.join().expect("spammer thread");

    let res = res.expect("the hide request itself must not error");
    assert!(
        matches!(
            res,
            OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::IncompleteObservation,
            }
        ),
        "an unobserved frame removal must be Partial, got {res:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_operation_is_dispatched_then_finalized() {
    let Some(scene) = Scene::open(b"tessera-decor-trace-stages") else {
        return;
    };
    scene.run_every_operation();

    let trace = scene.session.operation_traces();
    assert!(
        !trace.records().is_empty(),
        "trace records must not be empty"
    );
    common::assert_each_op_dispatched_then_finalized(
        &trace
            .records()
            .iter()
            .map(|r| (r.operation_id, r.stage))
            .collect::<Vec<_>>(),
        TraceStage::Sent,
        TraceStage::Final,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn trace_records_carry_the_instant_the_operation_ran() {
    let Some(scene) = Scene::open(b"tessera-decor-trace-instants") else {
        return;
    };
    let instants = scene.run_every_operation();

    let trace = scene.session.operation_traces();
    for t in instants {
        assert!(
            trace.records().iter().any(|r| r.at == t),
            "the operation at {t:?} left no trace record"
        );
    }
    for record in trace.records() {
        let first = trace
            .records_for(record.operation_id)
            .next()
            .expect("the record belongs to its own operation");
        assert_eq!(
            record.at, first.at,
            "op {:?} records must share stamped timestamp",
            record.operation_id
        );
    }
}
