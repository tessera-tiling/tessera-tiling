// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::Duration;

use crate::backoff::BackoffPolicy;

use crate::geometry::Rect;
use crate::layout::WindowId;

/// The shortest rest of a frame order given up on, before it is requested
/// again. A backend that remembers a refusal forgets it no later than this.
pub const REARM_FLOOR: Duration = Duration::from_secs(2);

/// The longest rest of a frame order given up on.
pub const REARM_CEILING: Duration = Duration::from_secs(30);

/// How the window manager answered a frame request.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SettleStatus {
    /// The window manager accepted the requested frame.
    Applied,
    /// The window manager accepted a different frame (`effective`).
    Clamped,
    /// The window manager refused the request.
    Rejected,
    /// The request was not sent on purpose.
    Suppressed,
}

/// The answer to one frame request.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SettleOutcome {
    pub window: WindowId,
    /// The frame that was requested; it ties the outcome to its order.
    pub requested: Rect,
    /// The frame the window manager left the window at.
    pub effective: Rect,
    pub status: SettleStatus,
}

/// How often, and for how long, the conciliator insists on an order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RetryPolicy {
    /// Requests sent for one order before it is reported as exhausted. Zero is
    /// a report-only mode: nothing is ever sent, and every order the
    /// observation does not satisfy is reported as exhausted with
    /// `attempts == 0`.
    pub max_attempts: u8,
    /// Time a request has to show its effect before it is due again. It is
    /// also how long an order must stay satisfied (or explained) for its
    /// budget to refill at the next divergence.
    pub settle_timeout: Duration,
}

impl Default for RetryPolicy {
    /// Two attempts, 500 ms each.
    fn default() -> Self {
        Self {
            max_attempts: 2,
            settle_timeout: Duration::from_millis(500),
        }
    }
}

impl RetryPolicy {
    /// How long a frame order given up on rests before it is tried again:
    /// [`REARM_FLOOR`], doubling per further give-up, capped at [`REARM_CEILING`].
    pub(super) fn rearm_backoff(&self) -> BackoffPolicy {
        BackoffPolicy {
            threshold: 1,
            base: REARM_FLOOR,
            max: REARM_CEILING,
        }
    }

    /// How long after its first request an unapplied frame order marks its
    /// window a late client: half a wait.
    pub(super) fn late_threshold(&self) -> Duration {
        self.settle_timeout / 2
    }

    /// How long after its last request an unapplied frame order still holds
    /// the space its window occupies: every attempt's wait, twice over. A
    /// client that applies a request late (a window manager waiting for the
    /// client to repaint) lands inside it; one that never moves stops holding
    /// space after it, so it cannot block its neighbours for good.
    pub(super) fn hold(&self) -> Duration {
        self.settle_timeout * u32::from(self.max_attempts).max(1) * 2
    }
}

/// Whether an outcome explains why the window sits at `observed` instead of
/// the requested frame.
///
/// A clamp explains a frame of another size. A frame that kept the requested
/// size and only moved is a displacement the window manager imposed (a panel
/// strut the layout area ignored), not a minimum the layout can learn from, so
/// it stays a divergence.
pub(super) fn explains(outcome: SettleOutcome, observed: Rect) -> bool {
    match outcome.status {
        SettleStatus::Applied => false,
        SettleStatus::Clamped => {
            outcome.effective == observed
                && (outcome.effective.width(), outcome.effective.height())
                    != (outcome.requested.width(), outcome.requested.height())
        }
        SettleStatus::Rejected | SettleStatus::Suppressed => outcome.effective == observed,
    }
}
