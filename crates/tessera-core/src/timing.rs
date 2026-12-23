// SPDX-License-Identifier: GPL-3.0-or-later
//! Timing constants the runtimes share. Time enters the core as a parameter;
//! these are the durations the core declares.

use std::time::Duration;
/// Group startup diagnostics and asynchronous shortcut refusals.
pub const START_NOTICE_WAIT: Duration = Duration::from_secs(2);

/// The longest the wake loop sleeps with nothing due: anything that neither a
/// descriptor nor a deadline announces (the watchdog) runs at least this often.
pub const HEARTBEAT: Duration = Duration::from_secs(1);
/// Fixed fallback polling interval and initial tick delay for runtimes without readiness notifications.
pub const POLL_INTERVAL: Duration = Duration::from_millis(16);
/// Time after a native drag-to-tile drop for its organizer to resize the window.
pub const NATIVE_TILE_SETTLE: Duration = Duration::from_millis(400);
/// How often to re-read a login item waiting for the user's approval.
pub const AUTOSTART_RECHECK: Duration = Duration::from_secs(2);
/// How long a native test waits for a live compositor session to reach an observable state.
pub const LIVE_SESSION_DEADLINE: Duration = Duration::from_secs(40);
/// How long a window-decoration hide may settle before it is restored.
pub const HIDE_SETTLE: Duration = Duration::from_millis(500);
/// Delay between restore polls at exit, when no later tick will arrive.
pub const EXIT_RESTORE_POLL: Duration = Duration::from_millis(10);
/// Pause before replacing the process so D-Bus can process the old app disconnect.
pub const RELAUNCH_SETTLE: Duration = Duration::from_millis(150);
/// Pause between a window's release and the next action on it.
pub const WINDOW_RELEASE_DELAY: Duration = Duration::from_millis(50);
/// First wait before retrying a failed or transient decoration change.
pub const RETRY_BASE: Duration = Duration::from_secs(1);
/// Maximum number of doublings in the decoration retry backoff.
pub const RETRY_MAX_SHIFT: u32 = 6;
/// Decoration retry wait, doubling per attempt up to the shared ceiling.
pub fn decoration_retry_backoff(attempts: u32) -> Duration {
    RETRY_BASE * (1 << attempts.min(RETRY_MAX_SHIFT))
}
