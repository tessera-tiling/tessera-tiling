// SPDX-License-Identifier: GPL-3.0-or-later
//! Every duration a backend's behaviour depends on, in one place.
//!
//! The constants are the platform-neutral defaults; [`BackendTimings`] groups them so a
//! [`SettlePolicy`](crate::SettlePolicy) can override one value where a platform fact demands
//! it, and says why. UI-only and application-loop durations stay in `tessera_core::timing`.

use std::time::Duration;

/// Deadline for ordinary window-manager state changes to settle.
pub const SETTLE_TIMEOUT: Duration = Duration::from_millis(250);
/// Longer deadline for resized clients to commit their new frame.
pub const FRAME_SETTLE_TIMEOUT: Duration = Duration::from_millis(1000);
/// How long a peer may take to answer the handshake before it counts as absent.
pub const HANDSHAKE_GRACE: Duration = Duration::from_secs(10);
/// Maximum wait for a synchronous backend call to finish.
pub const BACKEND_CALL_TIMEOUT: Duration = Duration::from_secs(5);
/// Maximum wait for a synchronous window-title read, in milliseconds.
pub const TITLE_READ_TIMEOUT_MS: u32 = 50;
/// Default time allowed for a mutating operation to be confirmed by observation.
///
/// Intermediate events do not extend this local monotonic deadline.
pub const DEFAULT_CONFIRMATION_TIMEOUT: Duration = Duration::from_secs(2);
/// Maximum time after a fullscreen leave during which a frame request is held for a client
/// whose frame extents are zero or still changing. A client that never settles falls through
/// to the send path once this expires. It covers a toolkit's shadow animation (about 190 ms)
/// plus [`CSD_EXTENTS_QUIET`].
pub const CSD_LEAVE_HOLD_GRACE: Duration = Duration::from_millis(400);
/// How long the client-side extents of a window that just left fullscreen must stay unchanged
/// before a held frame request is sent. The animation republishes the extents every frame
/// (about 16 ms apart); several frames of silence mean it is over.
pub const CSD_EXTENTS_QUIET: Duration = Duration::from_millis(64);
/// How often a reread-by-polling confirmation looks again.
pub const REREAD_INTERVAL: Duration = Duration::from_millis(2);
/// How long a pick waits for a click before it ends as cancelled.
pub const PICK_TIMEOUT: Duration = Duration::from_secs(10);
/// How often a pending interactive pick checks its deadline.
pub const PICK_TICK: Duration = Duration::from_millis(50);
/// Time allowed for the shortcut provider to query occupied bindings.
pub const SHORTCUT_QUERY_DEADLINE: Duration = Duration::from_secs(5);
/// Time allowed for one IPC command reply, including interleaved events.
pub const IPC_COMMAND_DEADLINE: Duration = Duration::from_secs(5);
/// How long a silent backend session remains live before the app drops it.
pub const SESSION_LIVENESS: Duration = Duration::from_secs(30);
/// How long a `Poll` from a compositor script waits for work before answering `Idle`.
pub const SCRIPT_POLL_WAIT: Duration = Duration::from_secs(20);
/// How long one whole compositor snapshot walk may take, however quickly each page is answered.
pub const SNAPSHOT_WALK_LIMIT: Duration = Duration::from_secs(60);
/// How long a quit waits for a compositor script to hear of it, and then for the last answers to
/// go out.
pub const SCRIPT_FAREWELL: Duration = Duration::from_millis(250);
/// Whether a paged snapshot walk spent its whole budget: the reader then asks for a new snapshot
/// and reports a timeout.
#[must_use]
pub fn walk_overran(elapsed: Duration, budget: Duration) -> bool {
    elapsed > budget
}
/// The pause between two looks at a list a compositor writes back while a component is removed.
pub const REMOVAL_SETTLE_PAUSE: Duration = Duration::from_millis(50);
/// How long KWin may take to describe its own D-Bus interface.
pub const INTROSPECT_LIMIT: Duration = Duration::from_secs(2);
/// Initial and minimum delay before retrying a KWin script `Hello`.
pub const HELLO_BACKOFF_MIN: Duration = Duration::from_secs(5);
/// Maximum delay before retrying a KWin script `Hello`.
pub const HELLO_BACKOFF_MAX: Duration = Duration::from_secs(60);

/// The delays between `Hello` retries, in the order a script uses them: each refusal moves to the
/// next, the last one repeats, and an accepted `Hello` starts over.
#[must_use]
pub fn hello_backoff_schedule() -> Vec<Duration> {
    std::iter::successors(Some(HELLO_BACKOFF_MIN), |delay| {
        (*delay < HELLO_BACKOFF_MAX).then(|| (*delay * 2).min(HELLO_BACKOFF_MAX))
    })
    .collect()
}

/// Every backend-semantic duration, as one value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BackendTimings {
    pub settle: Duration,
    pub frame_settle: Duration,
    pub handshake_grace: Duration,
    pub call: Duration,
    pub confirmation: Duration,
    pub csd_hold: Duration,
    pub csd_quiet: Duration,
    pub reread_interval: Duration,
    pub pick: Duration,
    pub ipc_command: Duration,
    pub snapshot_walk: Duration,
    pub hello_backoff_min: Duration,
    pub hello_backoff_max: Duration,
    pub liveness: Duration,
    pub script_poll: Duration,
}

impl BackendTimings {
    /// The defaults every adapter shares unless its policy documents a platform reason.
    pub const DEFAULT: Self = Self {
        settle: SETTLE_TIMEOUT,
        frame_settle: FRAME_SETTLE_TIMEOUT,
        handshake_grace: HANDSHAKE_GRACE,
        call: BACKEND_CALL_TIMEOUT,
        confirmation: DEFAULT_CONFIRMATION_TIMEOUT,
        csd_hold: CSD_LEAVE_HOLD_GRACE,
        csd_quiet: CSD_EXTENTS_QUIET,
        reread_interval: REREAD_INTERVAL,
        pick: PICK_TIMEOUT,
        ipc_command: IPC_COMMAND_DEADLINE,
        snapshot_walk: SNAPSHOT_WALK_LIMIT,
        hello_backoff_min: HELLO_BACKOFF_MIN,
        hello_backoff_max: HELLO_BACKOFF_MAX,
        liveness: SESSION_LIVENESS,
        script_poll: SCRIPT_POLL_WAIT,
    };
}

impl Default for BackendTimings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shared_timings_keep_their_published_values() {
        let timings = BackendTimings::DEFAULT;
        assert_eq!(timings.settle, Duration::from_millis(250));
        assert_eq!(timings.frame_settle, Duration::from_secs(1));
        assert_eq!(timings.handshake_grace, Duration::from_secs(10));
        assert_eq!(timings.call, Duration::from_secs(5));
        assert_eq!(timings.confirmation, Duration::from_secs(2));
        assert_eq!(timings.csd_hold, Duration::from_millis(400));
        assert_eq!(timings.csd_quiet, Duration::from_millis(64));
        assert_eq!(timings.pick, Duration::from_secs(10));
        assert_eq!(timings.ipc_command, Duration::from_secs(5));
        assert_eq!(timings.snapshot_walk, Duration::from_secs(60));
        assert_eq!(timings.hello_backoff_min, Duration::from_secs(5));
        assert_eq!(timings.hello_backoff_max, Duration::from_secs(60));
        assert_eq!(timings.liveness, Duration::from_secs(30));
        assert_eq!(timings.script_poll, Duration::from_secs(20));
        assert_eq!(PICK_TICK, Duration::from_millis(50));
        assert_eq!(INTROSPECT_LIMIT, Duration::from_secs(2));
    }
}

#[cfg(test)]
mod walk_tests {
    use super::{Duration, walk_overran};

    #[test]
    fn a_walk_overruns_only_past_its_budget() {
        let budget = Duration::from_secs(60);
        assert!(!walk_overran(budget, budget));
        assert!(walk_overran(budget + Duration::from_millis(1), budget));
    }
}

#[cfg(test)]
mod hello_tests {
    use super::{Duration, hello_backoff_schedule};

    #[test]
    fn the_greeting_interval_doubles_up_to_its_ceiling() {
        let secs = [5, 10, 20, 40, 60];
        assert_eq!(hello_backoff_schedule(), secs.map(Duration::from_secs));
    }
}
