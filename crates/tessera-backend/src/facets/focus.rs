// SPDX-License-Identifier: GPL-3.0-or-later
//! The focus facet.

use std::fmt;

use tessera_core::layout::WindowId;

use crate::operation::OperationResult;
use crate::registry::BackendError;

/// What a focus request achieved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FocusOutcome {
    /// Input focus moved to the target window.
    Executed { window: WindowId },
    /// The window already owned input focus.
    NoOp { window: WindowId },
}

impl FocusOutcome {
    /// Judges a peer-read focus against the request: `Some` only when the observed focused
    /// window is `window`; `unchanged` (the peer already had it focused) makes it a `NoOp`.
    #[must_use]
    pub fn confirm(window: WindowId, observed: Option<u64>, unchanged: bool) -> Option<Self> {
        (observed == Some(window.raw())).then_some(if unchanged {
            Self::NoOp { window }
        } else {
            Self::Executed { window }
        })
    }
}

/// Judges a focus request from the focus read before and after it.
///
/// `Some` only when `after` is `window`. Focusing the window that already owned focus is a
/// [`FocusOutcome::NoOp`] on every backend, so the rule is read from `before`, never from a
/// peer's say-so.
#[must_use]
pub fn confirm_focus(
    window: WindowId,
    before: Option<WindowId>,
    after: Option<WindowId>,
) -> Option<FocusOutcome> {
    FocusOutcome::confirm(window, after.map(WindowId::raw), before == Some(window))
}

impl FocusOutcome {
    #[must_use]
    pub const fn window(&self) -> WindowId {
        match *self {
            Self::Executed { window } | Self::NoOp { window } => window,
        }
    }

    #[must_use]
    pub const fn is_executed(&self) -> bool {
        matches!(self, Self::Executed { .. })
    }
}

impl fmt::Display for FocusOutcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Executed { window } => write!(formatter, "executed: window {window:?}"),
            Self::NoOp { window } => write!(formatter, "no-op: window {window:?}"),
        }
    }
}

/// What a pointer warp request achieved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WarpOutcome {
    /// The hardware pointer moved to the window frame.
    Executed { window: WindowId },
    /// The pointer was not moved.
    NoOp { window: WindowId },
}

impl WarpOutcome {
    #[must_use]
    pub const fn window(&self) -> WindowId {
        match *self {
            Self::Executed { window } | Self::NoOp { window } => window,
        }
    }

    #[must_use]
    pub const fn is_executed(&self) -> bool {
        matches!(self, Self::Executed { .. })
    }
}

impl fmt::Display for WarpOutcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Executed { window } => write!(formatter, "executed: window {window:?}"),
            Self::NoOp { window } => write!(formatter, "no-op: window {window:?}"),
        }
    }
}

/// Reads the currently focused window.
pub trait WindowFocusRead {
    /// Returns the window that currently owns input focus, if any.
    fn focused(&self) -> Result<Option<WindowId>, BackendError>;
}

/// Requests changing the focused window and optional pointer warping.
pub trait WindowFocusRequest {
    /// Requests that the window manager give input focus to `window`.
    /// If the window is minimized, the request restores it and gives it input focus.
    ///
    /// A window that already owns input focus is answered with [`FocusOutcome::NoOp`], on every
    /// backend; [`FocusOutcome::Executed`] means focus moved.
    fn focus(&self, window: WindowId) -> Result<OperationResult<FocusOutcome>, BackendError>;

    /// Requests that the hardware pointer move to the `window` frame.
    ///
    /// Returns [`OperationResult::Unsupported`] when the backend does not
    /// warp pointers at all, and a no-op outcome when the pointer was not
    /// moved because the window did not own focus or a drag was in progress.
    fn warp_pointer(&self, window: WindowId) -> Result<OperationResult<WarpOutcome>, BackendError>;
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn a_focus_request_on_the_focused_window_is_a_no_op() {
        let window = WindowId::new(7);
        let other = WindowId::new(8);
        assert_eq!(
            confirm_focus(window, Some(window), Some(window)),
            Some(FocusOutcome::NoOp { window })
        );
        assert_eq!(
            confirm_focus(window, Some(other), Some(window)),
            Some(FocusOutcome::Executed { window })
        );
        assert_eq!(
            confirm_focus(window, None, Some(window)),
            Some(FocusOutcome::Executed { window })
        );
        assert_eq!(confirm_focus(window, Some(other), Some(other)), None);
        assert_eq!(confirm_focus(window, Some(window), None), None);
    }

    #[test]
    fn confirm_applies_only_when_the_observed_focus_is_the_target() {
        let window = WindowId::new(7);
        assert_eq!(
            FocusOutcome::confirm(window, Some(7), false),
            Some(FocusOutcome::Executed { window })
        );
        assert_eq!(
            FocusOutcome::confirm(window, Some(7), true),
            Some(FocusOutcome::NoOp { window })
        );
        assert_eq!(FocusOutcome::confirm(window, Some(8), false), None);
        assert_eq!(FocusOutcome::confirm(window, None, false), None);
    }
}
