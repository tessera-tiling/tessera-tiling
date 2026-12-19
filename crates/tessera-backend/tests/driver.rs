// SPDX-License-Identifier: GPL-3.0-or-later
//! A delivered request is never `Applied`: only an observed state is, and a
//! missed deadline is a timeout. Time moves by hand, never by sleeping.

use std::time::Duration;

use tessera_backend::driver::{Judgment, Mechanism, OperationContext, RequestDecision, drive};
use tessera_backend::facets::{GeometryOutcome, GeometryStatus};
use tessera_backend::operation::Clock;
use tessera_backend::timing::DEFAULT_CONFIRMATION_TIMEOUT;
use tessera_backend::{BackendError, DiagnosticCode, OperationId, OperationResult, WindowId};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;
#[test]
fn an_unobserved_request_waits_then_times_out() {
    let clock = FakeClock::new();
    let deadline = clock.now() + DEFAULT_CONFIRMATION_TIMEOUT;
    let judge = |clock: &FakeClock| {
        OperationResult::<u32>::judge(None, OperationId::FIRST, deadline, clock)
    };

    assert!(judge(&clock).is_pending());
    clock.advance(DEFAULT_CONFIRMATION_TIMEOUT - Duration::from_millis(1));
    assert!(judge(&clock).is_pending());

    clock.advance(Duration::from_millis(1));
    let result = judge(&clock);
    assert!(!result.is_applied());
    assert_eq!(
        result.diagnostic(),
        Some(DiagnosticCode::ConfirmationTimeout)
    );
}

#[test]
fn an_observed_state_is_applied_at_the_clock_instant() {
    let clock = FakeClock::new();
    let deadline = clock.now() + DEFAULT_CONFIRMATION_TIMEOUT;
    clock.advance(Duration::from_millis(500));

    let result = OperationResult::judge(Some(7_u32), OperationId::FIRST, deadline, &clock);
    assert_eq!(
        result,
        OperationResult::Applied {
            observed: 7,
            at: clock.now(),
        }
    );
}

struct GeometryMechanism<'a> {
    target: Rect,
    previous: Option<Rect>,
    reread: Result<Option<Rect>, BackendError>,
    advance: Option<(&'a FakeClock, Duration)>,
    observed_calls: usize,
}

impl Mechanism for GeometryMechanism<'_> {
    type Sent = (Rect, Option<Rect>);
    type Observed = Rect;
    type Outcome = GeometryOutcome;

    fn request(&mut self) -> Result<RequestDecision<Self::Sent, Self::Outcome>, BackendError> {
        Ok(RequestDecision::Continue((self.target, self.previous)))
    }

    fn observe(&mut self, _sent: &Self::Sent) -> Result<Option<Self::Observed>, BackendError> {
        self.observed_calls += 1;
        if let Some((clock, by)) = self.advance {
            clock.advance(by);
        }
        self.reread.clone()
    }
}

struct ScalarMechanism {
    request_step: Option<Result<RequestDecision<(), u32>, BackendError>>,
    observe_step: Option<Result<Option<u32>, BackendError>>,
    observed_calls: usize,
}

impl Mechanism for ScalarMechanism {
    type Sent = ();
    type Observed = u32;
    type Outcome = u32;

    fn request(&mut self) -> Result<RequestDecision<Self::Sent, Self::Outcome>, BackendError> {
        self.request_step.take().expect("request called once")
    }

    fn observe(&mut self, _sent: &Self::Sent) -> Result<Option<Self::Observed>, BackendError> {
        self.observed_calls += 1;
        self.observe_step.take().expect("observe called once")
    }
}

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rect {
    Rect::new(x, y, w, h).expect("valid rect")
}

#[test]
fn drive_stamps_applied_with_fake_clock_after_request_and_observe() {
    let clock = FakeClock::new();
    let window = WindowId::new(10);
    let target = rect(0, 0, 800, 600);

    let mut mechanism = GeometryMechanism {
        target,
        previous: None,
        reread: Ok(Some(target)),
        advance: Some((&clock, Duration::from_millis(250))),
        observed_calls: 0,
    };

    let result = drive(
        &mut mechanism,
        OperationContext::immediate(&clock),
        |(target, previous), observed| match observed {
            Some(effective) => {
                GeometryOutcome::classify(window, target, effective, previous).into_judgment()
            }
            None => Judgment::Unconfirmed,
        },
    )
    .expect("drive succeeds");
    assert_eq!(mechanism.observed_calls, 1);
    assert_eq!(
        result,
        OperationResult::Applied {
            observed: GeometryOutcome::new(window, target, target, GeometryStatus::Applied),
            at: clock.now(),
        }
    );
}

#[test]
fn drive_reports_rejected_when_reread_matches_previous_frame() {
    let clock = FakeClock::new();
    let window = WindowId::new(11);
    let previous = rect(10, 10, 400, 300);
    let target = rect(0, 0, 800, 600);

    let mechanism = GeometryMechanism {
        target,
        previous: Some(previous),
        reread: Ok(Some(previous)),
        advance: None,
        observed_calls: 0,
    };

    let result = drive(
        mechanism,
        OperationContext::immediate(&clock),
        |(target, previous), observed| match observed {
            Some(effective) => {
                GeometryOutcome::classify(window, target, effective, previous).into_judgment()
            }
            None => Judgment::Unconfirmed,
        },
    )
    .expect("drive succeeds");
    assert_eq!(
        result,
        OperationResult::Partial {
            observed: Some(GeometryOutcome::new(
                window,
                target,
                previous,
                GeometryStatus::Rejected,
            )),
            detail: DiagnosticCode::IncompleteObservation,
        }
    );
}

#[test]
fn drive_reports_clamped_when_reread_differs_from_target_and_previous() {
    let clock = FakeClock::new();
    let window = WindowId::new(12);
    let previous = rect(10, 10, 400, 300);
    let target = rect(0, 0, 800, 600);
    let clamped = rect(0, 0, 640, 480);

    let mechanism = GeometryMechanism {
        target,
        previous: Some(previous),
        reread: Ok(Some(clamped)),
        advance: None,
        observed_calls: 0,
    };

    let result = drive(
        mechanism,
        OperationContext::immediate(&clock),
        |(target, previous), observed| match observed {
            Some(effective) => {
                GeometryOutcome::classify(window, target, effective, previous).into_judgment()
            }
            None => Judgment::Unconfirmed,
        },
    )
    .expect("drive succeeds");
    assert_eq!(
        result,
        OperationResult::Partial {
            observed: Some(GeometryOutcome::new(
                window,
                target,
                clamped,
                GeometryStatus::Clamped,
            )),
            detail: DiagnosticCode::IncompleteObservation,
        }
    );
}

#[test]
fn drive_preserves_partial_observation_and_unconfirmed_when_observe_is_none() {
    let clock = FakeClock::new();
    let partial_mechanism = ScalarMechanism {
        request_step: Some(Ok(RequestDecision::Continue(()))),
        observe_step: Some(Ok(Some(2_u32))),
        observed_calls: 0,
    };
    assert_eq!(
        drive(
            partial_mechanism,
            OperationContext::immediate(&clock),
            |(), observed| Judgment::Partial {
                observed,
                detail: DiagnosticCode::IncompleteObservation,
            },
        )
        .expect("drive succeeds"),
        OperationResult::Partial {
            observed: Some(2_u32),
            detail: DiagnosticCode::IncompleteObservation,
        }
    );

    let unconfirmed_mechanism = ScalarMechanism {
        request_step: Some(Ok(RequestDecision::Continue(()))),
        observe_step: Some(Ok(None)),
        observed_calls: 0,
    };
    assert_eq!(
        drive(
            unconfirmed_mechanism,
            OperationContext::immediate(&clock),
            |(), observed| match observed {
                Some(value) => Judgment::Applied(value),
                None => Judgment::Unconfirmed,
            },
        )
        .expect("drive succeeds"),
        OperationResult::unconfirmed()
    );
}

#[test]
fn drive_short_circuits_without_observing_and_respects_fake_clock_deadline() {
    let clock = FakeClock::new();
    let deadline = clock.now() + DEFAULT_CONFIRMATION_TIMEOUT;

    let mut denied = ScalarMechanism {
        request_step: Some(Ok(RequestDecision::ShortCircuit(Judgment::Denied(
            DiagnosticCode::PermissionRequired,
        )))),
        observe_step: None,
        observed_calls: 0,
    };
    assert_eq!(
        drive(
            &mut denied,
            OperationContext::with_deadline(OperationId::FIRST, deadline, &clock),
            |_, _| unreachable!("short-circuit must not judge"),
        )
        .expect("denied is a typed result"),
        OperationResult::Denied {
            reason: DiagnosticCode::PermissionRequired,
        }
    );
    assert_eq!(denied.observed_calls, 0);

    let pending_before = ScalarMechanism {
        request_step: Some(Ok(RequestDecision::Continue(()))),
        observe_step: Some(Ok(None)),
        observed_calls: 0,
    };
    assert_eq!(
        drive(
            pending_before,
            OperationContext::with_deadline(OperationId::FIRST, deadline, &clock),
            |_, _| Judgment::Pending,
        )
        .expect("pending succeeds"),
        OperationResult::PendingConfirmation {
            operation_id: OperationId::FIRST,
            deadline,
        }
    );

    clock.advance(DEFAULT_CONFIRMATION_TIMEOUT);
    let pending_expired = ScalarMechanism {
        request_step: Some(Ok(RequestDecision::Continue(()))),
        observe_step: Some(Ok(None)),
        observed_calls: 0,
    };
    assert_eq!(
        drive(
            pending_expired,
            OperationContext::with_deadline(OperationId::FIRST, deadline, &clock),
            |_, _| Judgment::Pending,
        )
        .expect("timeout succeeds"),
        OperationResult::timed_out()
    );
}

#[test]
fn drive_propagates_request_and_observe_errors() {
    let clock = FakeClock::new();
    let req_err = ScalarMechanism {
        request_step: Some(Err(BackendError::NoInventory)),
        observe_step: None,
        observed_calls: 0,
    };
    assert!(matches!(
        drive(req_err, OperationContext::immediate(&clock), |_, _| {
            unreachable!("request error must not judge")
        }),
        Err(BackendError::NoInventory)
    ));

    let obs_err = ScalarMechanism {
        request_step: Some(Ok(RequestDecision::Continue(()))),
        observe_step: Some(Err(BackendError::NoInventory)),
        observed_calls: 0,
    };
    assert!(matches!(
        drive(obs_err, OperationContext::immediate(&clock), |_, _| {
            unreachable!("observe error must not judge")
        }),
        Err(BackendError::NoInventory)
    ));
}
struct RequestObserveOnly {
    observed: Option<u32>,
    calls: usize,
}

impl Mechanism for RequestObserveOnly {
    type Sent = ();
    type Observed = u32;
    type Outcome = u32;

    fn request(&mut self) -> Result<RequestDecision<Self::Sent, Self::Outcome>, BackendError> {
        Ok(RequestDecision::Continue(()))
    }

    fn observe(&mut self, _: &Self::Sent) -> Result<Option<Self::Observed>, BackendError> {
        self.calls += 1;
        Ok(self.observed)
    }
}

#[test]
fn drive_owns_judgment_outside_adapter() {
    let clock = FakeClock::new();
    let mut mechanism = RequestObserveOnly {
        observed: Some(42),
        calls: 0,
    };
    let result = drive(
        &mut mechanism,
        OperationContext::immediate(&clock),
        |(), observed| match observed {
            Some(value) => Judgment::Applied(value),
            None => Judgment::Unconfirmed,
        },
    )
    .expect("drive succeeds");

    assert_eq!(mechanism.calls, 1);
    assert_eq!(
        result,
        OperationResult::Applied {
            observed: 42,
            at: clock.now(),
        }
    );
}

#[test]
fn drive_times_out_exactly_at_the_deadline_with_the_confirmation_timeout_diagnostic() {
    let clock = FakeClock::new();
    let deadline = clock.now() + DEFAULT_CONFIRMATION_TIMEOUT;
    let run = |clock: &FakeClock| {
        drive(
            ScalarMechanism {
                request_step: Some(Ok(RequestDecision::Continue(()))),
                observe_step: Some(Ok(None)),
                observed_calls: 0,
            },
            OperationContext::with_deadline(OperationId::FIRST, deadline, clock),
            |_, _| Judgment::Pending,
        )
        .expect("an unobserved request is a typed result")
    };

    clock.advance(DEFAULT_CONFIRMATION_TIMEOUT - Duration::from_millis(1));
    assert!(run(&clock).is_pending());

    clock.advance(Duration::from_millis(1));
    assert_eq!(
        run(&clock).diagnostic(),
        Some(DiagnosticCode::ConfirmationTimeout)
    );
}
