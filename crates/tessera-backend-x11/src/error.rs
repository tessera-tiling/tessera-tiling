// SPDX-License-Identifier: GPL-3.0-or-later
//! X11 fault classification: every X error the adapter reports as a typed `BackendError`.

use tessera_backend::{BackendError, WindowId};
use x11rb::errors::ReplyError;
use x11rb::protocol::ErrorKind;
use x11rb::protocol::xproto::Window;

/// What an X failure says about the platform call, by its type: a dead connection is
/// `Disconnected`, a missing extension `Unavailable`, an undecodable reply `Malformed`, and a
/// refused request (an X error reply, or a request the library could not send) `Refused`.
pub(crate) trait XFault {
    fn fault_kind(&self) -> tessera_backend::FaultKind;
}

impl XFault for x11rb::errors::ConnectionError {
    fn fault_kind(&self) -> tessera_backend::FaultKind {
        use tessera_backend::FaultKind;
        use x11rb::errors::ConnectionError as E;
        match self {
            E::IoError(_) => FaultKind::Disconnected,
            E::UnsupportedExtension => FaultKind::Unavailable,
            E::ParseError(_) => FaultKind::Malformed,
            // The library could not send the request, or the server could not take it.
            _ => FaultKind::Refused,
        }
    }
}

impl XFault for ReplyError {
    fn fault_kind(&self) -> tessera_backend::FaultKind {
        match self {
            Self::ConnectionError(error) => error.fault_kind(),
            Self::X11Error(_) => tessera_backend::FaultKind::Refused,
        }
    }
}

impl XFault for x11rb::errors::ReplyOrIdError {
    fn fault_kind(&self) -> tessera_backend::FaultKind {
        match self {
            Self::ConnectionError(error) => error.fault_kind(),
            Self::IdsExhausted => tessera_backend::FaultKind::Unavailable,
            Self::X11Error(_) => tessera_backend::FaultKind::Refused,
        }
    }
}

/// A helper process (`xfconf-query`) that could not be started or waited for.
impl XFault for std::io::Error {
    fn fault_kind(&self) -> tessera_backend::FaultKind {
        tessera_backend::FaultKind::Unavailable
    }
}

impl XFault for x11rb::errors::ConnectError {
    fn fault_kind(&self) -> tessera_backend::FaultKind {
        tessera_backend::FaultKind::Unavailable
    }
}

/// The `map_err` of a failed X request: a [`BackendError::Protocol`] that
/// names the request.
pub(crate) fn protocol_error<E: std::fmt::Display + XFault>(
    operation: tessera_backend::BackendOperation,
) -> impl FnOnce(E) -> BackendError {
    move |error| BackendError::fault(operation, error.fault_kind(), error.to_string())
}

/// The `map_err` of a property value that failed to decode: a
/// [`BackendError::malformed`] that names the property.
pub(crate) fn malformed<E: std::fmt::Display>(
    property: &'static str,
) -> impl FnOnce(E) -> BackendError {
    move |error| BackendError::malformed(property, error.to_string())
}

/// Whether the server refused a request because the window id no longer
/// exists: `BadWindow`, or `BadDrawable`, which `GetGeometry` answers for a
/// destroyed window.
fn window_vanished(error: &ReplyError) -> bool {
    matches!(
        error,
        ReplyError::X11Error(x11)
            if matches!(x11.error_kind, ErrorKind::Window | ErrorKind::Drawable)
    )
}

/// A request on `window` that the server refused, as the neutral error.
pub(crate) fn window_failure(
    window: Window,
    operation: tessera_backend::BackendOperation,
    error: ReplyError,
) -> BackendError {
    BackendError::window_refusal(
        WindowId::new(u64::from(window)),
        operation,
        window_vanished(&error),
        error.to_string(),
    )
}

#[cfg(test)]
mod xfwm4_errors {
    use super::*;

    fn x11_error(error_kind: ErrorKind) -> ReplyError {
        ReplyError::X11Error(x11rb::x11_utils::X11Error {
            error_kind,
            error_code: 0,
            sequence: 0,
            bad_value: 0,
            minor_opcode: 0,
            major_opcode: 0,
            extension_name: None,
            request_name: None,
        })
    }

    #[test]
    fn bad_window_is_window_gone() {
        assert!(matches!(
            window_failure(
                7,
                tessera_backend::BackendOperation::WindowInspect,
                x11_error(ErrorKind::Window),
            ),
            BackendError::WindowGone { window } if window == WindowId::new(7)
        ));
    }

    #[test]
    fn bad_drawable_is_window_gone() {
        assert!(matches!(
            window_failure(
                7,
                tessera_backend::BackendOperation::WindowGeometryRead,
                x11_error(ErrorKind::Drawable),
            ),
            BackendError::WindowGone { window } if window == WindowId::new(7)
        ));
    }

    #[test]
    fn any_other_refusal_stays_a_protocol_error() {
        for kind in [ErrorKind::Match, ErrorKind::Alloc, ErrorKind::Atom] {
            assert!(matches!(
                window_failure(
                    7,
                    tessera_backend::BackendOperation::WindowInspect,
                    x11_error(kind),
                ),
                BackendError::Protocol { .. }
            ));
        }
    }
}
