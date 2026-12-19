// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS Accessibility error types and mapping to Tessera backend contracts.

use tessera_backend::{
    Classify, ErrorClass, FaultKind, ReadFailure, WindowId, registry::BackendError,
};

/// macOS AXError codes from ApplicationServices/HIServices/AXUIElement.h.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, thiserror::Error)]
#[error("{description} ({code})", description = self.description(), code = self.code())]
pub enum AxError {
    /// General or unknown failure (`kAXErrorFailure` = -25200).
    Failure,
    /// Illegal argument passed (`kAXErrorIllegalArgument` = -25201).
    IllegalArgument,
    /// Invalid UI element (`kAXErrorInvalidUIElement` = -25202).
    InvalidUiElement,
    /// Invalid observer (`kAXErrorInvalidUIElementObserver` = -25203).
    InvalidUiElementObserver,
    /// Cannot complete operation (`kAXErrorCannotComplete` = -25204).
    CannotComplete,
    /// Attribute is unsupported (`kAXErrorAttributeUnsupported` = -25205).
    AttributeUnsupported,
    /// Action is unsupported (`kAXErrorActionUnsupported` = -25206).
    ActionUnsupported,
    /// Notification is unsupported (`kAXErrorNotificationUnsupported` = -25207).
    NotificationUnsupported,
    /// Accessibility feature or method is not implemented (`kAXErrorNotImplemented` = -25208).
    NotImplemented,
    /// Notification is already registered (`kAXErrorNotificationAlreadyRegistered` = -25209).
    NotificationAlreadyRegistered,
    /// Notification is not registered (`kAXErrorNotificationNotRegistered` = -25210).
    NotificationNotRegistered,
    /// Accessibility API is disabled in system preferences (`kAXErrorAPIDisabled` = -25211).
    ApiDisabled,
    /// Attribute or property has no value (`kAXErrorNoValue` = -25212).
    NoValue,
    /// Parameterized attribute is unsupported (`kAXErrorParameterizedAttributeUnsupported` = -25213).
    ParameterizedAttributeUnsupported,
    /// Not enough precision for the requested value (`kAXErrorNotEnoughPrecision` = -25214).
    NotEnoughPrecision,
    /// Code outside the `AXError.h` table, kept so new codes stay traceable.
    Unknown(i32),
}

impl AxError {
    /// Maps a raw `AXError` code; codes outside `AXError.h` are kept as [`Self::Unknown`].
    pub const fn from_code(code: i32) -> Result<(), Self> {
        Err(match code {
            0 => return Ok(()),
            -25200 => Self::Failure,
            -25201 => Self::IllegalArgument,
            -25202 => Self::InvalidUiElement,
            -25203 => Self::InvalidUiElementObserver,
            -25204 => Self::CannotComplete,
            -25205 => Self::AttributeUnsupported,
            -25206 => Self::ActionUnsupported,
            -25207 => Self::NotificationUnsupported,
            -25208 => Self::NotImplemented,
            -25209 => Self::NotificationAlreadyRegistered,
            -25210 => Self::NotificationNotRegistered,
            -25211 => Self::ApiDisabled,
            -25212 => Self::NoValue,
            -25213 => Self::ParameterizedAttributeUnsupported,
            -25214 => Self::NotEnoughPrecision,
            other => Self::Unknown(other),
        })
    }

    /// Raw `AXError` code; the inverse of [`Self::from_code`].
    #[must_use]
    pub const fn code(self) -> i32 {
        match self {
            Self::Failure => -25200,
            Self::IllegalArgument => -25201,
            Self::InvalidUiElement => -25202,
            Self::InvalidUiElementObserver => -25203,
            Self::CannotComplete => -25204,
            Self::AttributeUnsupported => -25205,
            Self::ActionUnsupported => -25206,
            Self::NotificationUnsupported => -25207,
            Self::NotImplemented => -25208,
            Self::NotificationAlreadyRegistered => -25209,
            Self::NotificationNotRegistered => -25210,
            Self::ApiDisabled => -25211,
            Self::NoValue => -25212,
            Self::ParameterizedAttributeUnsupported => -25213,
            Self::NotEnoughPrecision => -25214,
            Self::Unknown(code) => code,
        }
    }

    /// Human-readable description without the variant name.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Failure => "general failure",
            Self::IllegalArgument => "illegal argument",
            Self::InvalidUiElement => "invalid UI element",
            Self::InvalidUiElementObserver => "invalid observer",
            Self::CannotComplete => "cannot complete operation",
            Self::AttributeUnsupported => "attribute unsupported",
            Self::ActionUnsupported => "action unsupported",
            Self::NotificationUnsupported => "notification unsupported",
            Self::NotImplemented => "not implemented",
            Self::NotificationAlreadyRegistered => "notification already registered",
            Self::NotificationNotRegistered => "notification not registered",
            Self::ApiDisabled => "accessibility API disabled",
            Self::NoValue => "no value",
            Self::ParameterizedAttributeUnsupported => "parameterized attribute unsupported",
            Self::NotEnoughPrecision => "not enough precision",
            Self::Unknown(_) => "unrecognized AXError code",
        }
    }
}

impl AxError {
    /// Whether this AX error indicates an unsupported operation or attribute.
    #[must_use]
    pub const fn is_unsupported(self) -> bool {
        matches!(
            self,
            Self::AttributeUnsupported
                | Self::ActionUnsupported
                | Self::ParameterizedAttributeUnsupported
                | Self::NotImplemented
        )
    }

    /// Whether the app did not answer the AX call in time (`kAXErrorCannotComplete`, which the
    /// messaging timeout also reports): a write may still land, so its outcome is unknown.
    #[must_use]
    pub const fn is_confirmation_timeout(self) -> bool {
        matches!(self, Self::CannotComplete)
    }

    /// Whether this error from `AXObserverAddNotification` still leaves the notification
    /// registered (the success code is not an error, so only a repeat registration qualifies).
    #[must_use]
    pub const fn registration_settled(self) -> bool {
        matches!(self, Self::NotificationAlreadyRegistered)
    }

    /// Whether this AX error indicates an Accessibility permission failure or disabled API.
    #[must_use]
    pub const fn is_permission_denied(self) -> bool {
        matches!(self, Self::ApiDisabled)
    }

    /// What this failure says about the window the read was about.
    ///
    /// `kAXErrorCannotComplete` is the app being busy or unresponsive: the
    /// window is still there and the read is worth repeating. yabai retries the
    /// app on that code, Axis marks the app unresponsive, and openselection
    /// names it `ipcTimeoutOrBusy`. `kAXErrorInvalidUIElement` says the
    /// `AXUIElementRef` no longer names a window: it is gone for good.
    #[must_use]
    pub const fn failure(self) -> ReadFailure {
        match self {
            Self::CannotComplete => ReadFailure::Transient,
            Self::InvalidUiElement => ReadFailure::Gone,
            _ => ReadFailure::Other,
        }
    }
}

/// The class of an AX failure, one answer for every site. A vanished element and a busy app are
/// the target changing under the caller; a disabled API is a permission the user controls.
impl Classify for AxError {
    fn class(&self) -> ErrorClass {
        match self {
            Self::InvalidUiElement | Self::CannotComplete => ErrorClass::Transient,
            Self::ApiDisabled => ErrorClass::Refused,
            Self::Failure
            | Self::IllegalArgument
            | Self::InvalidUiElementObserver
            | Self::AttributeUnsupported
            | Self::ActionUnsupported
            | Self::NotificationUnsupported
            | Self::NotImplemented
            | Self::NotificationAlreadyRegistered
            | Self::NotificationNotRegistered
            | Self::NoValue
            | Self::ParameterizedAttributeUnsupported
            | Self::NotEnoughPrecision
            | Self::Unknown(_) => ErrorClass::Permanent,
        }
    }
}

/// Translates an [`AxError`] into the appropriate [`BackendError`].
#[must_use]
pub fn map_ax_error_to_backend_error(
    error: AxError,
    operation: tessera_backend::BackendOperation,
    context: &'static str,
) -> BackendError {
    if error.is_unsupported() {
        BackendError::UnsupportedOperation {
            operation,
            reason: tessera_backend::UnsupportedReason::PlatformCallUnsupported {
                call: context,
                code: error.code(),
            },
        }
    } else if error.is_permission_denied() {
        tessera_backend::trace::log_event_detail(
            crate::adapter::MACOS_SLUG,
            &format_args!("macOS Accessibility permission refused error={}", error),
        );
        BackendError::PermissionRequired { operation }
    } else if error.is_confirmation_timeout() {
        BackendError::fault(operation, FaultKind::Timeout, format!("{context}: {error}"))
    } else {
        BackendError::protocol(operation, format!("{context}: {error}"))
    }
}

/// [`map_ax_error_to_backend_error`] for a failure on `window`: an element that no longer names a
/// window is [`BackendError::WindowGone`], a transient error whatever call found it out.
#[must_use]
pub fn map_window_error(
    window: WindowId,
    error: AxError,
    operation: tessera_backend::BackendOperation,
    context: &'static str,
) -> BackendError {
    match error.failure() {
        ReadFailure::Gone => BackendError::WindowGone { window },
        _ => map_ax_error_to_backend_error(error, operation, context),
    }
}

impl From<AxError> for BackendError {
    fn from(error: AxError) -> Self {
        map_ax_error_to_backend_error(
            error,
            tessera_backend::BackendOperation::WindowInspect,
            "AX",
        )
    }
}

/// A failure reading the display list: an AX call or an unusable display scale.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum DisplayReadError {
    /// An AX call failed.
    #[error(transparent)]
    Ax(#[from] AxError),
    /// A backing scale factor outside the supported rational grid.
    #[error("backing scale factor {0} is not a positive finite number on the 1/120 or 1/1000 grid")]
    MalformedScale(f64),
    /// The display was read off the main thread, where `NSScreen` is not available.
    #[error("NSScreen is only readable on the main thread")]
    OffMainThread,
    /// The display has neither a stable UUID nor a usable name.
    #[error("display identity is unavailable")]
    IdentityUnknown,
    /// `CGDisplayRotation` is not one of 0, 90, 180 or 270 degrees.
    #[error("display rotation {0} is not 0, 90, 180 or 270 degrees")]
    MalformedRotation(f64),
}

impl Classify for DisplayReadError {
    fn class(&self) -> ErrorClass {
        match self {
            Self::Ax(error) => error.class(),
            Self::MalformedScale(_) | Self::IdentityUnknown | Self::MalformedRotation(_) => {
                ErrorClass::Permanent
            }
            Self::OffMainThread => ErrorClass::Fatal,
        }
    }
}

/// Translates a [`DisplayReadError`] into a [`BackendError`]. A malformed scale is reported as
/// malformed data: a default scale is never substituted.
#[must_use]
pub fn map_display_error(
    error: DisplayReadError,
    operation: tessera_backend::BackendOperation,
    context: &'static str,
) -> BackendError {
    match error {
        DisplayReadError::Ax(ax) => map_ax_error_to_backend_error(ax, operation, context),
        error @ DisplayReadError::MalformedScale(_) => {
            BackendError::malformed("backingScaleFactor", format!("{context}: {error}"))
        }
        DisplayReadError::OffMainThread => BackendError::fault(
            operation,
            FaultKind::Internal,
            format!("{context}: display scale is only readable on the main thread"),
        ),
        DisplayReadError::IdentityUnknown => BackendError::fault(
            operation,
            FaultKind::Unavailable,
            format!("{context}: display identity is unavailable"),
        ),
        DisplayReadError::MalformedRotation(degrees) => BackendError::malformed(
            "CGDisplayRotation",
            format!("{context}: {degrees} is not 0, 90, 180 or 270 degrees"),
        ),
    }
}
impl From<DisplayReadError> for BackendError {
    fn from(error: DisplayReadError) -> Self {
        map_display_error(
            error,
            tessera_backend::BackendOperation::OutputGeometryRead,
            "display",
        )
    }
}

/// Reads a lock as it stands after a panic: every lock in this crate guards plain values that
/// are replaced whole, so a panic while one is held leaves no half-written state.
pub(crate) fn recover<T>(guard: Result<T, std::sync::PoisonError<T>>) -> T {
    guard.unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Locks `mutex`, reading a poisoned one as it stands.
pub(crate) fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    recover(mutex.lock())
}

#[cfg(test)]
mod poison_tests {
    use std::sync::{Arc, Mutex};

    #[test]
    fn a_poisoned_lock_is_read_as_it_stands() {
        let mutex = Arc::new(Mutex::new(1));
        let held = Arc::clone(&mutex);
        let _ = std::thread::spawn(move || {
            let mut guard = held.lock().expect("fresh lock");
            *guard = 2;
            panic!("poison the lock");
        })
        .join();
        assert!(mutex.is_poisoned());
        assert_eq!(*super::lock(&mutex), 2);
    }
}
