// SPDX-License-Identifier: GPL-3.0-or-later
//! Operation result codes of `tessera-backend`, asserted against the
//! production `DiagnosticCode` classes and `BackendError::code`.

use strum::VariantArray;
use tessera_backend::{
    BackendError, BackendOperation, DecorationRefusal, DiagnosticCode, UnavailableReason,
    UnsupportedReason, WindowId,
};
use tessera_backend_test_support::contract::fakes::PRIMARY;

#[test]
fn every_diagnostic_code_is_in_exactly_one_class() {
    for &code in DiagnosticCode::VARIANTS {
        let classes = [code.is_denied(), code.is_unsupported(), code.is_partial()];
        assert_eq!(
            classes.iter().filter(|class| **class).count(),
            1,
            "{code:?} must be in exactly one class"
        );
    }
}

#[test]
fn every_backend_error_variant_maps_to_its_documented_code() {
    let window = WindowId::new(0x123);
    let operation = BackendOperation::WindowMove;
    let cases = [
        (
            BackendError::UnsupportedOperation {
                operation,
                reason: UnsupportedReason::NotImplemented,
            },
            DiagnosticCode::OperationAbsent,
        ),
        (
            BackendError::missing_required_operation(PRIMARY, operation),
            DiagnosticCode::OperationAbsent,
        ),
        (
            BackendError::CapabilityUnavailable {
                operation,
                detail: "no session bus".to_owned(),
            },
            DiagnosticCode::CapabilityUnavailable,
        ),
        (
            BackendError::PermissionRequired { operation },
            DiagnosticCode::PermissionRequired,
        ),
        (
            BackendError::protocol(tessera_backend::BackendOperation::WindowMove, "bad request"),
            DiagnosticCode::RequestFailed,
        ),
        (
            BackendError::malformed("title", "not utf-8"),
            DiagnosticCode::RequestFailed,
        ),
        (
            BackendError::DecorationsRefused {
                window,
                reason: DecorationRefusal::ClientSide,
            },
            DiagnosticCode::ClientSideDecoratedRefused,
        ),
        (
            BackendError::WindowGone { window },
            DiagnosticCode::ExternalChange,
        ),
        (
            BackendError::UnsupportedBackend { id: PRIMARY },
            DiagnosticCode::OperationAbsent,
        ),
        (
            BackendError::UnavailableBackend {
                id: PRIMARY,
                reason: UnavailableReason::DisplayConnectionFailed,
            },
            DiagnosticCode::CapabilityUnavailable,
        ),
        (
            BackendError::NoAvailableBackend {
                reasons: vec![(PRIMARY, UnavailableReason::DisplayConnectionFailed)],
            },
            DiagnosticCode::CapabilityUnavailable,
        ),
        (
            BackendError::NoInventory,
            DiagnosticCode::CapabilityUnavailable,
        ),
    ];
    for (error, code) in cases {
        // Exhaustive on purpose: a new variant fails to compile until it gets
        // a case above, so every variant stays covered.
        match &error {
            BackendError::UnsupportedBackend { .. }
            | BackendError::UnavailableBackend { .. }
            | BackendError::NoAvailableBackend { .. }
            | BackendError::UnsupportedOperation { .. }
            | BackendError::CapabilityUnavailable { .. }
            | BackendError::PermissionRequired { .. }
            | BackendError::Malformed { .. }
            | BackendError::Protocol { .. }
            | BackendError::WindowGone { .. }
            | BackendError::NoInventory
            | BackendError::DecorationsRefused { .. } => {}
        }
        assert_eq!(error.code(), code, "{error}");
    }
}
