// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(unused_imports)]
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::*;
use tessera_core::layout::WindowId;

#[test]
fn a_fault_kind_decides_the_class_of_a_protocol_error() {
    let operation = BackendOperation::WindowMove;
    for (kind, class) in [
        (FaultKind::Refused, ErrorClass::Refused),
        (FaultKind::Timeout, ErrorClass::Transient),
        (FaultKind::StaleState, ErrorClass::Transient),
        (FaultKind::Disconnected, ErrorClass::Fatal),
        (FaultKind::Malformed, ErrorClass::Permanent),
        (FaultKind::Unavailable, ErrorClass::Permanent),
        (FaultKind::Internal, ErrorClass::Fatal),
    ] {
        let error = BackendError::fault(operation, kind, "d");
        assert_eq!(error.fault_kind(), Some(kind));
        assert_eq!(error.class(), class, "{kind:?}");
    }
    assert_eq!(
        BackendError::malformed("p", "d").fault_kind(),
        Some(FaultKind::Malformed)
    );
    assert_eq!(BackendError::NoInventory.fault_kind(), None);
}

#[test]
fn a_retry_decision_reads_the_class_not_the_diagnostic_code() {
    let timeout = BackendError::fault(BackendOperation::WindowMove, FaultKind::Timeout, "d");
    assert!(matches!(OpFailure::from(timeout), OpFailure::Transient(_)));
    let refused = BackendError::protocol(BackendOperation::WindowMove, "d");
    assert!(matches!(OpFailure::from(refused), OpFailure::Fatal(_)));
}

#[test]
fn a_refusal_on_a_vanished_window_is_window_gone_and_any_other_is_a_protocol_error() {
    let window = WindowId::new(7);
    assert!(matches!(
        BackendError::window_refusal(window, BackendOperation::WindowInspect, true, "BadWindow"),
        BackendError::WindowGone { window: gone } if gone == window
    ));
    assert!(matches!(
        BackendError::window_refusal(window, BackendOperation::WindowInspect, false, "BadAlloc"),
        BackendError::Protocol { operation: BackendOperation::WindowInspect, kind: FaultKind::Refused, ref detail } if detail == "BadAlloc"
    ));
}

#[test]
fn only_the_shell_extension_causes_await_an_installable_component() {
    let detail = || String::from("x");
    let kind = IntegrationKind::ShellExtension;
    for reason in [
        UnavailableReason::IntegrationAbsent { kind },
        UnavailableReason::IntegrationIncompatible {
            kind,
            detail: detail(),
        },
        UnavailableReason::PeerUnverified {
            kind,
            detail: detail(),
        },
        UnavailableReason::PeerRefused {
            kind,
            detail: detail(),
        },
    ] {
        assert!(reason.awaits_installable_component(), "{reason:?}");
    }
    let kind = IntegrationKind::CompositorScript;
    for reason in [
        UnavailableReason::DisplayConnectionFailed,
        UnavailableReason::DisplayScreenMissing,
        UnavailableReason::ProtocolAtomsUnavailable,
        UnavailableReason::WindowManagerCheckAbsent,
        UnavailableReason::WrongWindowManager {
            expected: "wm",
            found: detail(),
        },
        UnavailableReason::WindowManagerQueryFailed { detail: detail() },
        UnavailableReason::IntegrationAbsent { kind },
        UnavailableReason::IntegrationIncompatible {
            kind,
            detail: detail(),
        },
        UnavailableReason::PeerUnverified {
            kind,
            detail: detail(),
        },
        UnavailableReason::PeerRefused {
            kind,
            detail: detail(),
        },
        UnavailableReason::MissingRequiredOperation {
            operation: BackendOperation::WindowMove,
        },
        UnavailableReason::InspectionSessionFailed { detail: detail() },
        UnavailableReason::ClientStartFailed { detail: detail() },
    ] {
        assert!(!reason.awaits_installable_component(), "{reason:?}");
    }
}
