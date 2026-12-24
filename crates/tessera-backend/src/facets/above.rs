// SPDX-License-Identifier: GPL-3.0-or-later
//! The window-above facet.

use tessera_core::layout::WindowId;

use crate::operation::OperationResult;
use crate::registry::BackendError;

/// What a keep-above request achieved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowAboveOutcome {
    /// The window was below the others and the session now shows it above.
    Executed { window: WindowId },
    /// The window was already above the others.
    NoOp { window: WindowId },
}

impl WindowAboveOutcome {
    /// `Some` only when the peer read the above state back: a delivered request is not an
    /// applied change.
    #[must_use]
    pub fn confirm(window: WindowId, observed_above: bool) -> Option<Self> {
        observed_above.then_some(Self::Executed { window })
    }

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

impl std::fmt::Display for WindowAboveOutcome {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Executed { window } => write!(formatter, "executed: window {window:?} above"),
            Self::NoOp { window } => write!(formatter, "no-op: window {window:?} above"),
        }
    }
}

/// Keeps a window of this process above the windows of other applications.
///
/// Such a window is feedback over the work of the user, so it takes no focus either, not even
/// when the user presses it.
///
/// The facet is optional: an adapter without it reports the operation as unsupported through
/// the default [`crate::SessionDriver::window_above`], never as a success that changed
/// nothing.
pub trait WindowAbove {
    /// Installs any focus hints needed before a feedback window maps. The window
    /// may still be unmanaged. This step makes no request to change its layer.
    fn prepare_no_focus(&self, window: WindowId) -> Result<(), BackendError>;

    /// Asks the window manager to keep `window` above the others.
    ///
    /// [`OperationResult::Applied`] only once the session's own state shows the window above;
    /// a request the state does not confirm is [`OperationResult::Partial`], and an adapter
    /// that cannot stack windows at all answers [`OperationResult::Unsupported`]. Nothing is
    /// retried.
    fn keep_window_above(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowAboveOutcome>, BackendError>;

    /// Whether the platform shows `window` above the others right now, read independently of
    /// any request: the evidence a delivered request is judged against. `Ok(None)` when the
    /// adapter has no such read.
    fn window_is_above(&self, window: WindowId) -> Result<Option<bool>, BackendError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirm_requires_the_observed_above_state() {
        let window = WindowId::new(1);
        assert_eq!(
            WindowAboveOutcome::confirm(window, true),
            Some(WindowAboveOutcome::Executed { window })
        );
        assert_eq!(WindowAboveOutcome::confirm(window, false), None);
    }
}
