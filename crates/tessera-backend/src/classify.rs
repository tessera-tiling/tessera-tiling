// SPDX-License-Identifier: GPL-3.0-or-later
//! What a failure means for the caller: its [`ErrorClass`], one answer for every error type.
//!
//! A retry, a log level or a user message reads the class, never the free-text detail of an
//! error. Every error enum an adapter keeps for its own mechanism implements [`Classify`] with an
//! exhaustive `match`, so a variant added without a class does not compile.

/// What a failure means for whoever handles it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ErrorClass {
    /// The target changed or the platform was busy: the same request may succeed later.
    Transient,
    /// The request cannot succeed as asked, and asking again will not change that.
    Permanent,
    /// The platform declined on purpose (a permission, a policy): the request is not retried
    /// until something the user controls changes.
    Refused,
    /// The session is unusable: it is torn down and selected again.
    Fatal,
}

impl ErrorClass {
    /// Whether repeating the request unchanged may succeed.
    #[must_use]
    pub const fn is_retryable(self) -> bool {
        matches!(self, Self::Transient)
    }
}

/// What went wrong with a platform call, in no platform's vocabulary.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum FaultKind {
    /// The platform answered that it will not do this.
    Refused,
    /// The platform did not answer in time.
    Timeout,
    /// The observation on which the request depends must be refreshed.
    StaleState,
    /// The connection to the platform ended.
    Disconnected,
    /// The platform answered with a reply or property that is structurally invalid.
    Malformed,
    /// The platform does not offer what the call needs right now.
    Unavailable,
    /// A fault in Tessera's own use of the platform.
    Internal,
}

impl FaultKind {
    /// The class of a failure of this kind.
    #[must_use]
    pub const fn class(self) -> ErrorClass {
        match self {
            Self::Refused => ErrorClass::Refused,
            Self::Timeout | Self::StaleState => ErrorClass::Transient,
            Self::Malformed | Self::Unavailable => ErrorClass::Permanent,
            Self::Disconnected | Self::Internal => ErrorClass::Fatal,
        }
    }

    /// Stable identifier for logs and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::Timeout => "timeout",
            Self::StaleState => "stale_state",
            Self::Disconnected => "disconnected",
            Self::Malformed => "malformed",
            Self::Unavailable => "unavailable",
            Self::Internal => "internal",
        }
    }
}

/// An error that knows its [`ErrorClass`].
///
/// Implement it with an exhaustive `match` and no wildcard arm: that is what makes a new variant
/// pick a class at compile time.
pub trait Classify {
    /// The class of this failure.
    fn class(&self) -> ErrorClass;
}

impl Classify for FaultKind {
    fn class(&self) -> ErrorClass {
        (*self).class()
    }
}
