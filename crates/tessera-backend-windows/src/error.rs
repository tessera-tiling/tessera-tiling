// SPDX-License-Identifier: GPL-3.0-or-later
//! `Win32CallError`: a failed Win32 call, its code, and its classification.

use crate::types::{ERROR_ACCESS_DENIED, Hwnd};
use tessera_backend::{BackendError, BackendOperation, Classify, ErrorClass, FaultKind};

/// Typed Win32 call failure.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum Win32CallError {
    /// Win32 `ERROR_ACCESS_DENIED` (5) - UIPI elevated target refusal.
    #[error("access denied (UIPI)")]
    AccessDenied,
    /// Window handle does not exist or was destroyed.
    #[error("window {0:?} is gone")]
    WindowGone(Hwnd),
    /// The window stopped pumping messages (`IsHungAppWindow`): the call was never sent, because
    /// `SetWindowPos`/`ShowWindow` would block the caller until the window answers.
    #[error("window {0:?} is not responding")]
    Unresponsive(Hwnd),
    /// Generic Win32 / COM error code.
    #[error("Win32 error {code:#010x}: {message}")]
    ApiError { code: u32, message: String },
}

impl Win32CallError {
    /// Classifies a call on window `hwnd` that failed with `code`, a Win32 error or an `HRESULT`.
    ///
    /// A window that no longer exists wins over the code: every call on a dead `HWND` fails with
    /// whatever the system picks, and reporting that as a UIPI refusal would be a false denial.
    #[must_use]
    pub fn from_failure(
        hwnd: Hwnd,
        window_exists: bool,
        code: u32,
        message: impl Into<String>,
    ) -> Self {
        if !window_exists {
            return Self::WindowGone(hwnd);
        }
        if win32_code(code) == ERROR_ACCESS_DENIED {
            return Self::AccessDenied;
        }
        Self::from_code(code, message)
    }

    /// Classifies a failure that names no window (`EnumDisplayMonitors`, a call not made at all):
    /// never a UIPI refusal and never a gone window.
    #[must_use]
    pub fn from_code(code: u32, message: impl Into<String>) -> Self {
        Self::ApiError {
            code: win32_code(code),
            message: message.into(),
        }
    }
}

impl Win32CallError {
    /// What the call's failure means in no platform's vocabulary; `Err` carries the window that
    /// no longer exists, which is its own error rather than a fault.
    const fn fault(&self) -> Result<FaultKind, Hwnd> {
        match self {
            Self::AccessDenied => Ok(FaultKind::Refused),
            Self::WindowGone(hwnd) => Err(*hwnd),
            Self::Unresponsive(_) => Ok(FaultKind::Timeout),
            Self::ApiError { .. } => Ok(FaultKind::Unavailable),
        }
    }

    /// The backend error of a failed `operation` call: a vanished window is [`BackendError::WindowGone`],
    /// the rest a fault of the kind [`Self::fault`] names.
    #[must_use]
    pub fn backend_error(&self, operation: BackendOperation) -> BackendError {
        match self.fault() {
            Ok(kind) => BackendError::fault(operation, kind, self.to_string()),
            Err(hwnd) => BackendError::WindowGone {
                window: hwnd.to_window_id(),
            },
        }
    }
}

impl Classify for Win32CallError {
    fn class(&self) -> ErrorClass {
        self.fault().map_or(ErrorClass::Transient, FaultKind::class)
    }
}

/// The Win32 error inside an `HRESULT` made by `HRESULT_FROM_WIN32` (`0x8007_xxxx`); any other
/// value is returned whole.
const fn win32_code(code: u32) -> u32 {
    const FACILITY_WIN32_HRESULT: u32 = 0x8007;
    if code >> 16 == FACILITY_WIN32_HRESULT {
        code & 0xFFFF
    } else {
        code
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Hwnd = Hwnd::new(7);

    #[test]
    fn every_failure_has_the_class_of_the_backend_error_it_becomes() {
        use tessera_backend::{BackendOperation::WindowMove, Classify, ErrorClass};

        let failures = [
            (Win32CallError::AccessDenied, ErrorClass::Refused),
            (Win32CallError::WindowGone(WINDOW), ErrorClass::Transient),
            (Win32CallError::Unresponsive(WINDOW), ErrorClass::Transient),
            (Win32CallError::from_code(87, "bad"), ErrorClass::Permanent),
        ];
        for (failure, class) in failures {
            assert_eq!(failure.class(), class, "{failure:?}");
            assert_eq!(
                failure.backend_error(WindowMove).class(),
                class,
                "{failure:?}"
            );
        }
        assert_eq!(
            Win32CallError::WindowGone(WINDOW).backend_error(WindowMove),
            tessera_backend::BackendError::WindowGone {
                window: WINDOW.to_window_id()
            }
        );
    }

    #[test]
    fn access_denied_is_a_refusal_as_a_win32_code_and_as_an_hresult() {
        for code in [5, 0x8007_0005] {
            assert_eq!(
                Win32CallError::from_failure(WINDOW, true, code, "x"),
                Win32CallError::AccessDenied,
                "code {code:#x}"
            );
        }
    }

    #[test]
    fn a_destroyed_window_is_gone_even_when_the_code_says_access_denied() {
        assert_eq!(
            Win32CallError::from_failure(WINDOW, false, 5, "x"),
            Win32CallError::WindowGone(WINDOW)
        );
    }

    #[test]
    fn other_failures_keep_the_win32_number_and_the_message() {
        // HRESULT_FROM_WIN32(ERROR_INVALID_PARAMETER); E_FAIL is not a Win32 HRESULT, so it stays whole.
        assert_eq!(
            Win32CallError::from_failure(WINDOW, true, 0x8007_0057, "bad"),
            Win32CallError::ApiError {
                code: 87,
                message: "bad".into()
            }
        );
        assert_eq!(
            Win32CallError::from_code(0x8000_4005, "fail"),
            Win32CallError::ApiError {
                code: 0x8000_4005,
                message: "fail".into()
            }
        );
    }

    #[test]
    fn an_hresult_displays_in_hex() {
        assert_eq!(
            Win32CallError::from_code(0x8000_4005, "fail").to_string(),
            "Win32 error 0x80004005: fail"
        );
    }

    #[test]
    fn a_failure_that_names_no_window_is_never_a_refusal() {
        assert_eq!(
            Win32CallError::from_code(5, "enum"),
            Win32CallError::ApiError {
                code: 5,
                message: "enum".into()
            }
        );
    }
}
