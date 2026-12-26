// SPDX-License-Identifier: GPL-3.0-or-later
//! ChangeFailure: why the session refused a change.

/// Why a preferences change did not take effect.
///
/// The two cases ask for different answers from the window: a refused value
/// goes back to the last confirmed one with its reason under the control,
/// while a value the session could not write stays in the field, because the
/// reader typed it and may retry.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, thiserror::Error)]
#[error("{}", self.message())]
pub enum ChangeFailure {
    /// The session refused the value; the localized reason is shown under the
    /// control.
    Rejected(String),
    /// The session refuses the value until the user grants a permission the
    /// platform withholds; the localized reason is shown like a rejection, and
    /// what helps is the permission, not a retry.
    NeedsPermission(String),
    /// The windows of a monitor do not fit with the value; the localized reason is shown like a
    /// rejection.
    NoRoom {
        /// The localized reason.
        message: String,
        /// The name the monitor is listed by.
        output: String,
    },
    /// The value was valid but the configuration could not be written.
    NotSaved {
        /// A short localized sentence the window shows; it names no path and
        /// no system error.
        message: String,
        /// The technical reason (path, system error), for the diagnostic
        /// report only.
        detail: String,
    },
    /// The session did not answer in time; the localized reason is shown like a rejection.
    NoAnswer(String),
}

impl ChangeFailure {
    /// The text to show under the control, when the edit itself was refused.
    /// A write failure is shown by the window, not under the control.
    pub fn rejection(&self) -> Option<&str> {
        match self {
            Self::Rejected(message)
            | Self::NeedsPermission(message)
            | Self::NoRoom { message, .. }
            | Self::NoAnswer(message) => Some(message),
            Self::NotSaved { .. } => None,
        }
    }

    /// The localized text the window shows for the failure.
    pub fn message(&self) -> &str {
        match self {
            Self::Rejected(message)
            | Self::NeedsPermission(message)
            | Self::NoAnswer(message)
            | Self::NoRoom { message, .. }
            | Self::NotSaved { message, .. } => message,
        }
    }

    /// Whether the valid value could not be written, so the reader keeps it
    /// and may retry.
    pub fn is_not_saved(&self) -> bool {
        matches!(self, Self::NotSaved { .. })
    }
}
