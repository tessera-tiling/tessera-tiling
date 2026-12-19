// SPDX-License-Identifier: GPL-3.0-or-later
//! A scheduled return to the source workspace that the backend refuses must
//! not fail the tick: the failure streak of the poll loop would stop the
//! controller after ten of them while no event is drained.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::{Decorated, Driver, Factory, Fixture, Input, Shared, load_fixture_in};

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use tessera_app::message_ids;
use tessera_app::wiring::Reply;
use tessera_backend::{
    BackendError, BackendEvent, BackendFactory, DiagnosticCode, OperationResult, Probe,
    SessionDriver, WindowId, WorkspaceActivation, WorkspaceActivationOutcome,
};
use tessera_core::WorkspaceId;
use tessera_core::commands::{Command, WorkspaceTarget};
use tessera_i18n::Localizer;

const NORMAL: u8 = 0;
const REFUSE: u8 = 1;
const FAIL: u8 = 2;
/// The common fake's workspace activation, except that it answers
/// `Unsupported` while `mode` is `REFUSE` and a protocol error while it is
/// `FAIL`.
struct RefusingActivation {
    inner: Driver,
    mode: Arc<AtomicU8>,
}

impl WorkspaceActivation for RefusingActivation {
    fn activate(
        &self,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WorkspaceActivationOutcome>, BackendError> {
        match self.mode.load(Ordering::SeqCst) {
            REFUSE => {
                self.inner
                    .0
                    .record(format!("activate-refused:{}", workspace.raw()));
                return Ok(OperationResult::Unsupported {
                    reason: DiagnosticCode::OperationAbsent,
                });
            }
            FAIL => {
                self.inner
                    .0
                    .record(format!("activate-failed:{}", workspace.raw()));
                return Err(BackendError::protocol(
                    tessera_backend::BackendOperation::WorkspaceActivate,
                    "boom",
                ));
            }
            _ => {}
        }
        self.inner.activate(workspace)
    }
}

struct RefusingFactory {
    shared: Arc<Shared>,
    mode: Arc<AtomicU8>,
}

impl BackendFactory for RefusingFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> Probe {
        Factory(Arc::clone(&self.shared)).probe()
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        let activation = RefusingActivation {
            inner: Driver(Arc::clone(&self.shared)),
            mode: Arc::clone(&self.mode),
        };
        Ok(Box::new(
            Decorated::new(Box::new(Driver(Arc::clone(&self.shared))))
                .with_workspace_activation(Arc::new(activation)),
        ))
    }
}

/// A fixture over [`RefusingFactory`] on the `tall` layout, plus the switch that
/// picks how workspace activation answers.
fn refusing_fixture() -> (Fixture, Arc<AtomicU8>) {
    let shared = Arc::new(Shared::default());
    let mode = Arc::new(AtomicU8::new(NORMAL));
    let factory: &'static RefusingFactory = Box::leak(Box::new(RefusingFactory {
        shared: Arc::clone(&shared),
        mode: Arc::clone(&mode),
    }));
    let fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        "layouts: [tall]\nfollow-space-thrown-windows: false\n",
        None,
        shared,
        factory,
        "en",
    );
    (fx, mode)
}

#[test]
fn a_refused_workspace_return_neither_fails_the_tick_nor_stops_the_drain() {
    let (mut fx, mode) = refusing_fixture();
    let clock = fx.manual_clock();

    // The throw follows the window and schedules the return.
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ThrowWorkspace(WorkspaceTarget::Right),
    ))
    .map(drop)
    .unwrap();
    mode.store(REFUSE, Ordering::SeqCst);
    fx.shared.take();
    let _ = fx.take_feedback();
    // The return is due, the backend refuses it, and an event waits.
    clock.advance(Duration::from_secs(2));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::ActiveWindowChanged(Some(WindowId::new(2))));
    for tick in 0..2 {
        let reply = fx.handle(Input::Tick);
        assert!(
            matches!(reply, Ok(Reply::Ticked { .. })),
            "tick {tick} failed: {reply:?}"
        );
    }

    assert!(
        fx.shared.events.lock().unwrap().is_empty(),
        "the tick left the queued event undrained"
    );
    let attempts = fx
        .shared
        .take()
        .iter()
        .filter(|entry| entry.starts_with("activate-refused:"))
        .count();
    assert_eq!(attempts, 1, "the refused return is not retried forever");
    let refusal = Localizer::with_locale("en").text(message_ids::BACKEND_UNSUPPORTED);
    let reported_refusals = fx
        .take_feedback()
        .into_iter()
        .filter(|msg| msg.contains(&refusal))
        .count();
    assert_eq!(reported_refusals, 1, "the refusal is reported once");
}

#[test]
fn a_failing_workspace_return_is_retried_a_bounded_number_of_times() {
    let (mut fx, mode) = refusing_fixture();
    let clock = fx.manual_clock();

    fx.handle(tessera_app::wiring::Input::Command(
        Command::ThrowWorkspace(WorkspaceTarget::Right),
    ))
    .map(drop)
    .unwrap();
    mode.store(FAIL, Ordering::SeqCst);
    fx.shared.take();
    clock.advance(Duration::from_secs(2));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::ActiveWindowChanged(Some(WindowId::new(2))));

    let first = fx.handle(Input::Tick);
    assert!(
        first.is_err(),
        "the failed return must fail the tick: {first:?}"
    );
    assert!(
        fx.shared.events.lock().unwrap().is_empty(),
        "the failure must not stop the drain"
    );
    let second = fx.handle(Input::Tick);
    let third = fx.handle(Input::Tick);
    assert!(
        second.is_err() && third.is_err(),
        "the return is retried within its bound: {second:?} {third:?}"
    );
    let fourth = fx.handle(Input::Tick);
    assert!(
        matches!(fourth, Ok(Reply::Ticked { .. })),
        "the return is dropped after its bounded retries: {fourth:?}"
    );
    let attempts = fx
        .shared
        .take()
        .iter()
        .filter(|entry| entry.starts_with("activate-failed:"))
        .count();
    assert_eq!(attempts, 3);
}
