// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared operation outcomes: the timed-out and unconfirmed partials, and the
//! geometry classification every adapter must agree on.

use std::time::Duration;

use tessera_backend::confirm::confirm_replied_state;
use tessera_backend::facets::{GeometryOutcome, GeometryStatus};
use tessera_backend::operation::Clock;
use tessera_backend::timing::BackendTimings;
use tessera_backend::{DiagnosticCode, OperationResult, WindowId};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;

fn r(x: i32, y: i32, w: u32, h: u32) -> Rect {
    Rect::new(x, y, w, h).unwrap()
}

const WIN: WindowId = WindowId::new(1);

#[test]
fn timed_out_is_a_partial_with_no_observation() {
    assert_eq!(
        OperationResult::<()>::timed_out(),
        OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::ConfirmationTimeout,
        }
    );
}

#[test]
fn unconfirmed_is_a_partial_with_no_observation() {
    assert_eq!(
        OperationResult::<()>::unconfirmed(),
        OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::IncompleteObservation,
        }
    );
}
#[test]
fn refused_is_a_denial_with_request_failed_diagnostic() {
    assert_eq!(
        OperationResult::<()>::refused(),
        OperationResult::Denied {
            reason: DiagnosticCode::RequestFailed,
        }
    );
}

#[test]
fn permission_denial_uses_permission_required_diagnostic() {
    assert_eq!(
        OperationResult::<()>::permission_required(),
        OperationResult::Denied {
            reason: DiagnosticCode::PermissionRequired,
        }
    );
}

#[test]
fn classify_exact_target_is_applied_even_when_previous_equals_it() {
    let t = r(0, 0, 100, 100);
    assert_eq!(
        GeometryOutcome::classify(WIN, t, t, Some(t)).status,
        GeometryStatus::Applied
    );
}

#[test]
fn classify_reread_equal_to_previous_is_rejected() {
    let held = r(5, 5, 50, 50);
    assert_eq!(
        GeometryOutcome::classify(WIN, r(0, 0, 100, 100), held, Some(held)).status,
        GeometryStatus::Rejected
    );
}

#[test]
fn classify_other_frame_is_clamped() {
    for previous in [None, Some(r(9, 9, 9, 9))] {
        assert_eq!(
            GeometryOutcome::classify(WIN, r(0, 0, 100, 100), r(5, 5, 50, 50), previous).status,
            GeometryStatus::Clamped
        );
    }
}

#[test]
fn confirm_stamps_applied_with_the_injected_clock() {
    let clock = FakeClock::new();
    clock.advance(Duration::from_secs(7));
    let t = r(0, 0, 100, 100);
    let result = GeometryOutcome::confirm(&clock, WIN, t, t, None);
    assert_eq!(
        result,
        OperationResult::Applied {
            observed: GeometryOutcome::classify(WIN, t, t, None),
            at: clock.now(),
        }
    );
}

#[test]
fn confirm_keeps_a_mismatch_as_partial_with_the_classified_observation() {
    let clock = FakeClock::new();
    let (t, got) = (r(0, 0, 100, 100), r(5, 5, 50, 50));
    assert_eq!(
        GeometryOutcome::confirm(&clock, WIN, t, got, Some(got)),
        OperationResult::Partial {
            observed: Some(GeometryOutcome::classify(WIN, t, got, Some(got))),
            detail: DiagnosticCode::IncompleteObservation,
        }
    );
}

#[test]
fn error_display_is_code_only() {
    use tessera_backend::BackendError;
    use tessera_backend::capabilities::BackendOperation;
    let op = BackendOperation::WindowMove;
    let cases = [
        (
            BackendError::PermissionRequired { operation: op },
            DiagnosticCode::PermissionRequired,
            "requires a user-granted",
        ),
        (
            BackendError::NoInventory,
            DiagnosticCode::CapabilityUnavailable,
            "observes no window inventory",
        ),
        (
            BackendError::WindowGone { window: WIN },
            DiagnosticCode::ExternalChange,
            "no longer exists",
        ),
        (
            BackendError::protocol(tessera_backend::BackendOperation::WindowMove, "refused"),
            DiagnosticCode::RequestFailed,
            "window manager request",
        ),
    ];
    for (error, code, prose) in cases {
        let text = error.to_string();
        assert!(text.starts_with(&code.to_string()), "{text}");
        assert!(!text.contains(prose), "{text}");
    }
}

#[test]
fn reaching_a_clamped_frame_is_a_clamp_of_the_frame_asked_for() {
    let clock = FakeClock::new();
    let (asked, sent) = (r(0, 0, 900, 700), r(0, 0, 800, 600));
    let reached = GeometryOutcome::confirm(&clock, WIN, sent, sent, None);
    assert_eq!(
        GeometryOutcome::against_request(reached.clone(), sent),
        reached
    );
    assert_eq!(
        GeometryOutcome::against_request(reached, asked),
        OperationResult::Partial {
            observed: Some(GeometryOutcome::new(
                WIN,
                asked,
                sent,
                GeometryStatus::Clamped
            )),
            detail: DiagnosticCode::IncompleteObservation,
        }
    );
    let held = r(5, 5, 50, 50);
    let ignored = GeometryOutcome::confirm(&clock, WIN, sent, held, Some(held));
    assert_eq!(
        GeometryOutcome::against_request(ignored, asked),
        OperationResult::Partial {
            observed: Some(GeometryOutcome::new(
                WIN,
                asked,
                held,
                GeometryStatus::Rejected
            )),
            detail: DiagnosticCode::IncompleteObservation,
        }
    );
}

#[test]
fn a_command_without_a_reply_says_whether_it_could_have_been_served() {
    use tessera_backend::Unanswered;
    assert_eq!(
        Unanswered::Unavailable.into_result::<()>(),
        OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable
        }
    );
    assert_eq!(
        Unanswered::Refused(DiagnosticCode::StaleEpoch).into_result::<()>(),
        OperationResult::Denied {
            reason: DiagnosticCode::StaleEpoch
        }
    );
    assert_eq!(
        Unanswered::TimedOut.into_result::<()>(),
        OperationResult::timed_out()
    );
    assert_eq!(
        Unanswered::OtherObservation.into_result::<()>(),
        OperationResult::unconfirmed()
    );
}

#[test]
fn a_replied_state_is_applied_only_on_a_matching_observation() {
    let clock = FakeClock::new();
    let confirm = |seen: &u32, unchanged: bool| (*seen == 2).then_some(unchanged);
    let judge = |first: u32, unchanged, signals: &[u32]| {
        let mut signals = signals.iter().copied();
        confirm_replied_state(
            &clock,
            BackendTimings::DEFAULT.settle,
            &first,
            unchanged,
            |_| signals.next(),
            confirm,
        )
    };
    assert_eq!(judge(2, true, &[]).observed(), Some(&true));
    // A signalled state changed after the request, whatever the reply said.
    assert_eq!(judge(1, true, &[1, 2]).observed(), Some(&false));
    assert_eq!(judge(1, false, &[1]), OperationResult::unconfirmed());
}
#[test]
fn a_refused_geometry_write_that_moved_the_frame_keeps_its_refusal_detail() {
    let clock = FakeClock::new();
    let before = r(1, 2, 100, 80);
    let after = r(5, 6, 90, 70);
    let target = r(10, 20, 300, 200);
    let result = tessera_backend::GeometryOutcome::after_refused_write(
        &clock,
        WIN,
        target,
        before,
        Some(DiagnosticCode::PermissionRequired),
        || Some(after),
    );
    assert_eq!(
        result,
        Some(OperationResult::Partial {
            observed: Some(GeometryOutcome::classify(WIN, target, after, Some(before))),
            detail: DiagnosticCode::PermissionRequired,
        })
    );
    assert_eq!(
        tessera_backend::GeometryOutcome::after_refused_write(
            &clock,
            WIN,
            target,
            before,
            Some(DiagnosticCode::PermissionRequired),
            || Some(before),
        ),
        None
    );
}

#[test]
fn unobserved_background_writes_are_partial_or_unsupported() {
    assert_eq!(
        OperationResult::<()>::unobserved_write(true),
        OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::IncompleteObservation,
        }
    );
    assert_eq!(
        OperationResult::<()>::unobserved_write(false),
        OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable,
        }
    );
}

#[test]
fn state_requests_are_unconfirmed_when_sent_and_noop_when_the_helper_sends_nothing() {
    let clock = FakeClock::new();
    let noop = tessera_backend::facets::WindowStateOutcome {
        window: WIN,
        status: tessera_backend::facets::RequestStatus::NoOp,
    };
    let mut readback = false;
    assert_eq!(
        OperationResult::<tessera_backend::facets::WindowStateOutcome>::after_unobserved_send(
            true,
            || {
                readback = true;
                Ok::<_, ()>(OperationResult::applied(noop, &clock))
            },
        ),
        Ok(OperationResult::unconfirmed())
    );
    assert!(
        !readback,
        "sent operations must not invent a no-op observation"
    );
    assert_eq!(
        OperationResult::<tessera_backend::facets::WindowStateOutcome>::after_unobserved_send(
            false,
            || Ok::<_, ()>(OperationResult::applied(noop, &clock)),
        ),
        Ok(OperationResult::Applied {
            observed: noop,
            at: clock.now(),
        })
    );
}

#[test]
fn show_state_is_applied_only_when_the_immediate_reread_matches() {
    let clock = FakeClock::new();
    let outcome = tessera_backend::facets::WindowStateOutcome {
        window: WIN,
        status: tessera_backend::facets::RequestStatus::Executed,
    };

    assert_eq!(
        OperationResult::confirm_equal(Some(&2), &2, outcome, &clock),
        OperationResult::Applied {
            observed: outcome,
            at: clock.now(),
        }
    );
    assert_eq!(
        OperationResult::<tessera_backend::facets::WindowStateOutcome>::confirm_equal(
            Some(&1),
            &2,
            outcome,
            &clock,
        ),
        OperationResult::unconfirmed()
    );
    assert_eq!(
        OperationResult::<tessera_backend::facets::WindowStateOutcome>::confirm_equal(
            None, &2, outcome, &clock,
        ),
        OperationResult::unconfirmed()
    );
}

#[test]
fn refusal_evidence_maps_to_neutral_denial_codes() {
    use tessera_backend::operation::OperationRefusal;

    assert_eq!(
        OperationResult::<()>::from_refusal(OperationRefusal::PermissionRequired),
        OperationResult::Denied {
            reason: DiagnosticCode::PermissionRequired,
        }
    );
    assert_eq!(
        OperationResult::<()>::from_refusal(OperationRefusal::Unresponsive),
        OperationResult::Denied {
            reason: DiagnosticCode::RequestFailed,
        }
    );
}
