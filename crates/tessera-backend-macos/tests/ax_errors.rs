// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests moved out of `src/error.rs`; they use the public API of `tessera_backend_macos::error`.

use tessera_backend::{BackendError, BackendOperation, ReadFailure};
use tessera_backend_macos::error::{AxError, DisplayReadError, map_display_error};

#[test]
fn malformed_scale_mapping_uses_error_display_text() {
    let expected = format!("scale: {}", DisplayReadError::MalformedScale(0.5));
    let error = map_display_error(
        DisplayReadError::MalformedScale(0.5),
        BackendOperation::OutputGeometryRead,
        "scale",
    );
    let BackendError::Malformed { detail, .. } = error else {
        panic!("malformed scale must remain a malformed-data error");
    };
    assert_eq!(detail, expected);
}

#[test]
fn ax_errors_map_to_shared_read_failures() {
    assert_eq!(AxError::CannotComplete.failure(), ReadFailure::Transient);
    assert_eq!(AxError::InvalidUiElement.failure(), ReadFailure::Gone);
    assert_eq!(AxError::NoValue.failure(), ReadFailure::Other);
}

#[test]
fn codes_match_ax_error_h() {
    assert_eq!(AxError::NotImplemented.code(), -25208);
    assert_eq!(AxError::NotificationNotRegistered.code(), -25210);
    assert_eq!(AxError::ApiDisabled.code(), -25211);
    assert_eq!(AxError::NoValue.code(), -25212);
    assert_eq!(AxError::ParameterizedAttributeUnsupported.code(), -25213);
    assert_eq!(AxError::NotEnoughPrecision.code(), -25214);
}

#[test]
fn from_code_round_trips_known_codes_and_keeps_unknown_codes() {
    for code in [-25200, -25204, -25205, -25208, -25211, -25212, -25214] {
        assert_eq!(AxError::from_code(code).unwrap_err().code(), code);
    }
    assert_eq!(AxError::from_code(-99999), Err(AxError::Unknown(-99999)));
    assert_eq!(AxError::from_code(7), Err(AxError::Unknown(7)));
}

#[test]
fn the_success_code_is_not_an_error() {
    assert_eq!(AxError::from_code(0), Ok(()));
}

/// `system::check` turns every non-success code into this error, so an unlisted code must
/// surface as a reported protocol failure: never success, never an unsupported or denied
/// outcome it was not proven to be.
#[test]
fn an_unknown_code_is_reported_as_a_failure_and_never_as_success_unsupported_or_denied() {
    use tessera_backend::{BackendError, BackendOperation};

    let unknown = AxError::from_code(-99999).unwrap_err();
    assert!(!unknown.is_unsupported());
    assert!(!unknown.is_permission_denied());
    assert!(!unknown.registration_settled());
    match tessera_backend_macos::error::map_ax_error_to_backend_error(
        unknown,
        BackendOperation::WindowMove,
        "move",
    ) {
        BackendError::Protocol { detail, .. } => assert!(detail.contains("-99999"), "{detail}"),
        other => panic!("an unknown code must be a protocol failure, got {other:?}"),
    }
}

#[test]
fn display_hides_variant_name() {
    assert_eq!(
        AxError::ApiDisabled.to_string(),
        "accessibility API disabled (-25211)"
    );
}

#[test]
fn only_already_registered_settles_a_failed_registration() {
    assert!(AxError::NotificationAlreadyRegistered.registration_settled());
    assert!(!AxError::CannotComplete.registration_settled());
    assert!(
        !AxError::from_code(-99999)
            .unwrap_err()
            .registration_settled()
    );
}
#[test]
fn from_ax_error_preserves_variants_and_diagnostic_codes() {
    use tessera_backend::DiagnosticCode;

    let perm = BackendError::from(AxError::ApiDisabled);
    assert!(matches!(perm, BackendError::PermissionRequired { .. }));
    assert_eq!(perm.code(), DiagnosticCode::PermissionRequired);

    for unsupported in [
        AxError::AttributeUnsupported,
        AxError::ActionUnsupported,
        AxError::ParameterizedAttributeUnsupported,
        AxError::NotImplemented,
    ] {
        let err = BackendError::from(unsupported);
        assert!(
            matches!(err, BackendError::UnsupportedOperation { .. }),
            "{unsupported:?} -> {err:?}"
        );
        assert_eq!(err.code(), DiagnosticCode::OperationAbsent);
    }

    for proto in [
        AxError::Failure,
        AxError::CannotComplete,
        AxError::Unknown(-99999),
    ] {
        let err = BackendError::from(proto);
        assert!(
            matches!(err, BackendError::Protocol { .. }),
            "{proto:?} -> {err:?}"
        );
        assert_eq!(err.code(), DiagnosticCode::RequestFailed);
    }

    fn propagate_ax() -> Result<(), BackendError> {
        Err(AxError::ActionUnsupported)?;
        Ok(())
    }
    assert_eq!(
        propagate_ax().unwrap_err().code(),
        DiagnosticCode::OperationAbsent
    );
}

#[test]
fn from_display_read_error_preserves_variants_and_diagnostic_codes() {
    use tessera_backend::DiagnosticCode;

    let perm = BackendError::from(DisplayReadError::Ax(AxError::ApiDisabled));
    assert!(matches!(perm, BackendError::PermissionRequired { .. }));
    assert_eq!(perm.code(), DiagnosticCode::PermissionRequired);

    let unsup = BackendError::from(DisplayReadError::Ax(AxError::AttributeUnsupported));
    assert!(matches!(unsup, BackendError::UnsupportedOperation { .. }));
    assert_eq!(unsup.code(), DiagnosticCode::OperationAbsent);

    let scale = BackendError::from(DisplayReadError::MalformedScale(0.5));
    assert!(matches!(scale, BackendError::Malformed { .. }));
    assert_eq!(scale.code(), DiagnosticCode::RequestFailed);

    let rot = BackendError::from(DisplayReadError::MalformedRotation(45.0));
    assert!(matches!(rot, BackendError::Malformed { .. }));
    assert_eq!(rot.code(), DiagnosticCode::RequestFailed);

    for proto in [
        DisplayReadError::OffMainThread,
        DisplayReadError::IdentityUnknown,
    ] {
        let err = BackendError::from(proto);
        assert!(
            matches!(err, BackendError::Protocol { .. }),
            "{proto:?} -> {err:?}"
        );
        assert_eq!(err.code(), DiagnosticCode::RequestFailed);
    }

    fn propagate_display() -> Result<(), BackendError> {
        Err(DisplayReadError::MalformedScale(0.5))?;
        Ok(())
    }
    assert!(matches!(
        propagate_display().unwrap_err(),
        BackendError::Malformed { .. }
    ));
}

#[test]
fn every_error_enum_classifies_what_it_means_for_the_caller() {
    use tessera_backend::{Classify, ErrorClass::*};
    use tessera_backend_macos::hotkeys::HotkeyError;

    assert_eq!(AxError::InvalidUiElement.class(), Transient);
    assert_eq!(AxError::CannotComplete.class(), Transient);
    assert_eq!(AxError::ApiDisabled.class(), Refused);
    assert_eq!(AxError::AttributeUnsupported.class(), Permanent);
    assert_eq!(AxError::Unknown(-99999).class(), Permanent);
    assert_eq!(
        DisplayReadError::Ax(AxError::CannotComplete).class(),
        Transient
    );
    assert_eq!(DisplayReadError::MalformedScale(0.5).class(), Permanent);
    assert_eq!(DisplayReadError::OffMainThread.class(), Fatal);
    assert_eq!(HotkeyError::Taken.class(), Refused);
    assert_eq!(HotkeyError::Failed(-50).class(), Permanent);
}

#[test]
fn a_vanished_or_busy_window_is_a_transient_backend_error() {
    use tessera_backend::{Classify, ErrorClass, WindowId};

    let window = WindowId::new(7);
    for error in [AxError::InvalidUiElement, AxError::CannotComplete] {
        let mapped = tessera_backend_macos::error::map_window_error(
            window,
            error,
            BackendOperation::WindowMove,
            "move",
        );
        assert_eq!(mapped.class(), ErrorClass::Transient, "{error:?}");
    }
    let gone = tessera_backend_macos::error::map_window_error(
        window,
        AxError::InvalidUiElement,
        BackendOperation::WindowMove,
        "move",
    );
    assert!(matches!(gone, BackendError::WindowGone { window: w } if w == window));
}
