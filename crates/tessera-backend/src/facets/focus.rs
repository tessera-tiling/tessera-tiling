// SPDX-License-Identifier: GPL-3.0-or-later
//! The focus facet.

use std::fmt;

use tessera_core::layout::WindowId;

use crate::operation::OperationResult;
use crate::registry::BackendError;

/// What a focus plan reports when restore is not observed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RestoreFailurePolicy {
    Unconfirmed,
    Refuse,
}

/// The neutral action for one focus request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FocusPlan {
    NoOp {
        window: WindowId,
    },
    Focus {
        window: WindowId,
    },
    RestoreThenFocus {
        window: WindowId,
        failure: RestoreFailurePolicy,
    },
}

/// Chooses the focus action from the observed focus and minimized state.
#[must_use]
pub fn plan_focus(
    window: WindowId,
    before: Option<WindowId>,
    minimized: bool,
    failure: RestoreFailurePolicy,
) -> FocusPlan {
    if minimized {
        FocusPlan::RestoreThenFocus { window, failure }
    } else if before == Some(window) {
        FocusPlan::NoOp { window }
    } else {
        FocusPlan::Focus { window }
    }
}

impl FocusPlan {
    /// Whether the neutral plan requires a focus request after restore.
    #[must_use]
    pub const fn should_request_focus_after_restore(self, restored: Option<bool>) -> bool {
        match self {
            Self::NoOp { .. } => false,
            Self::Focus { .. } => true,
            Self::RestoreThenFocus {
                failure: RestoreFailurePolicy::Unconfirmed,
                ..
            } => true,
            Self::RestoreThenFocus {
                failure: RestoreFailurePolicy::Refuse,
                ..
            } => matches!(restored, Some(true)),
        }
    }

    /// Confirms the plan from fresh focus and restore observations.
    #[must_use]
    pub fn result(
        self,
        focused_after: Option<WindowId>,
        restored: Option<bool>,
        clock: &dyn crate::operation::Clock,
    ) -> OperationResult<FocusOutcome> {
        let window = match self {
            Self::NoOp { window } => {
                return OperationResult::applied(FocusOutcome::NoOp { window }, clock);
            }
            Self::Focus { window } => window,
            Self::RestoreThenFocus { window, failure } => {
                if restored != Some(true) {
                    return match failure {
                        RestoreFailurePolicy::Unconfirmed => OperationResult::unconfirmed(),
                        RestoreFailurePolicy::Refuse => OperationResult::refused(),
                    };
                }
                window
            }
        };
        confirm_focus(window, None, focused_after)
            .map_or_else(OperationResult::unconfirmed, |outcome| {
                OperationResult::applied(outcome, clock)
            })
    }

    /// Some focus APIs report the target as unchanged when activation cannot be confirmed.
    pub fn result_with_unconfirmed_noop(
        self,
        window: WindowId,
        focused_after: Option<WindowId>,
        restored: Option<bool>,
        clock: &dyn crate::operation::Clock,
    ) -> OperationResult<FocusOutcome> {
        match self.result(focused_after, restored, clock) {
            OperationResult::Partial { detail, .. } => OperationResult::Partial {
                observed: Some(FocusOutcome::NoOp { window }),
                detail,
            },
            result => result,
        }
    }
}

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
    #[test]
    fn focus_plan_owns_restore_and_observation_verdicts() {
        use crate::operation::{Clock, TestClock};

        let (window, other) = (WindowId::new(7), WindowId::new(8));
        let clock = TestClock::new();
        let noop = plan_focus(
            window,
            Some(window),
            false,
            RestoreFailurePolicy::Unconfirmed,
        );
        assert_eq!(noop, FocusPlan::NoOp { window });
        assert_eq!(
            noop.result(None, None, &clock),
            OperationResult::Applied {
                observed: FocusOutcome::NoOp { window },
                at: clock.now(),
            }
        );

        let restore = plan_focus(window, Some(other), true, RestoreFailurePolicy::Unconfirmed);
        assert_eq!(
            restore,
            FocusPlan::RestoreThenFocus {
                window,
                failure: RestoreFailurePolicy::Unconfirmed,
            }
        );
        assert_eq!(
            restore.result(Some(window), Some(false), &clock),
            OperationResult::unconfirmed()
        );
        assert_eq!(
            restore.result(Some(window), Some(true), &clock),
            OperationResult::Applied {
                observed: FocusOutcome::Executed { window },
                at: clock.now(),
            }
        );

        let focus = plan_focus(
            window,
            Some(other),
            false,
            RestoreFailurePolicy::Unconfirmed,
        );
        assert_eq!(focus, FocusPlan::Focus { window });
        assert_eq!(
            focus.result(Some(other), None, &clock),
            OperationResult::unconfirmed()
        );
    }
    #[test]
    fn restore_failure_policy_preserves_adapter_sequences() {
        use crate::operation::TestClock;

        let window = WindowId::new(7);
        let clock = TestClock::new();
        let macos = plan_focus(window, None, true, RestoreFailurePolicy::Unconfirmed);
        assert!(macos.should_request_focus_after_restore(Some(false)));
        assert_eq!(
            macos.result(Some(window), Some(false), &clock),
            OperationResult::unconfirmed()
        );

        let windows = plan_focus(window, None, true, RestoreFailurePolicy::Refuse);
        assert!(!windows.should_request_focus_after_restore(Some(false)));
        assert_eq!(
            windows.result(Some(window), Some(false), &clock),
            OperationResult::refused()
        );
        assert!(windows.should_request_focus_after_restore(Some(true)));
    }
}
