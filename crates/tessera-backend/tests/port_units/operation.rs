// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(unused_imports)]
use std::time::Duration;
use tessera_backend::timing::BACKEND_CALL_TIMEOUT;
use tessera_backend::timing::FRAME_SETTLE_TIMEOUT;
use tessera_backend::timing::SETTLE_TIMEOUT;
use tessera_backend::*;
use tessera_core::geometry::Rect;

#[test]
fn settle_budgets_keep_normal_and_frame_deadlines_distinct() {
    assert_eq!(SETTLE_TIMEOUT, Duration::from_millis(250));
    assert_eq!(FRAME_SETTLE_TIMEOUT, Duration::from_millis(1000));
}

fn observed() -> Rect {
    Rect::new(0, 0, 100, 100).expect("valid rect")
}

#[test]
fn a_partial_keeps_the_observation_and_the_diagnostic() {
    let partial = OperationResult::Partial {
        observed: Some(observed()),
        detail: DiagnosticCode::ConfirmationTimeout,
    };
    assert!(!partial.is_applied());
    assert_eq!(partial.observed(), Some(&observed()));
    assert_eq!(
        partial.diagnostic(),
        Some(DiagnosticCode::ConfirmationTimeout)
    );
    assert!(partial.diagnostic().is_some_and(DiagnosticCode::is_partial));
}

#[test]
fn a_refusal_and_an_absent_operation_stay_distinct() {
    let denied = OperationResult::<Rect>::Denied {
        reason: DiagnosticCode::PermissionRequired,
    };
    let unsupported = OperationResult::<Rect>::Unsupported {
        reason: DiagnosticCode::OperationAbsent,
    };
    assert!(denied.diagnostic().is_some_and(DiagnosticCode::is_denied));
    assert!(
        unsupported
            .diagnostic()
            .is_some_and(DiagnosticCode::is_unsupported)
    );
    assert!(
        !denied
            .diagnostic()
            .is_some_and(DiagnosticCode::is_unsupported)
    );
    assert!(
        !unsupported
            .diagnostic()
            .is_some_and(DiagnosticCode::is_denied)
    );
}

#[test]
fn settle_policy_exposes_default_and_overridden_budgets() {
    struct DefaultPolicy;
    impl SettlePolicy for DefaultPolicy {}

    struct CustomPolicy;
    impl SettlePolicy for CustomPolicy {
        fn settle_budgets(&self) -> SettleBudgets {
            SettleBudgets {
                frame_settle_ms: 2500,
                ..SettleBudgets::DEFAULT
            }
        }
    }

    assert_eq!(DefaultPolicy.settle_budgets(), SettleBudgets::DEFAULT);
    assert_eq!(CustomPolicy.settle_budgets().frame_settle_ms, 2500);
    assert_eq!(
        CustomPolicy.settle_budgets().handshake_grace_ms,
        SettleBudgets::DEFAULT.handshake_grace_ms
    );
    assert_eq!(
        SettleBudgets::DEFAULT.state_settle_ms,
        SETTLE_TIMEOUT.as_millis() as u64
    );
    assert_eq!(
        SettleBudgets::DEFAULT.backend_call_ms,
        BACKEND_CALL_TIMEOUT.as_millis() as u64
    );
}
