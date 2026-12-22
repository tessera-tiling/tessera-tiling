// SPDX-License-Identifier: GPL-3.0-or-later
//! Operational timeouts the core owns.
//!
//! A timeout is a core value: the platform layer never invents one. The
//! numbers live only here and every backend reads them.

use std::time::Duration;

/// How long a connected observer waits before it asks again for a selection the caller
/// already refused (an integrity drift that is fixed in place raises no new connection).
pub const RESELECT_AFTER: Duration = Duration::from_secs(5);

/// The pause between two polls of an asynchronous effect.
pub const POLL_STEP: Duration = Duration::from_millis(10);

/// How long the pointer must stay put before the window under it counts as
/// entered: the settle gives the relayout path a stable window to classify.
pub const HOVER_SETTLE: Duration = Duration::from_millis(60);

/// Longest a drag's last move can trail the release in an adapter's
/// notifications.
pub const LATE_MOVE_GRACE: Duration = Duration::from_millis(250);

/// How long a cancel waits for the release of a pressed button before it ends
/// a pick anyway.
pub const CANCEL_GRACE: Duration = Duration::from_secs(2);

/// How often the application checks whether an asynchronous pick has ended.
pub const PICK_POLL_INTERVAL: Duration = Duration::from_millis(50);

/// Time between the unconditional resyncs of an observer thread: retries apps
/// whose window system was not ready when they launched.
pub const RESYNC_PERIOD: Duration = Duration::from_secs(10);

/// How long one wait of an observer thread lasts; bounds the latency of its
/// stop and resync requests.
pub const OBSERVER_SLICE: Duration = Duration::from_millis(250);
/// Pointer slack around a window frame that still counts as a grab.
pub const GRAB_MARGIN: i32 = 8;
/// How far inside a window frame, on both axes, a corner still resizes the window: deeper than
/// an edge ([`GRAB_MARGIN`]), as the pointer grabs a rounded corner from inside.
pub const RESIZE_CORNER: i32 = 16;

/// Smallest per-axis size change from drag start that makes a resize.
pub const RESIZE_MIN_DELTA: u32 = 8;

/// Smallest per-axis position change that counts as a move.
pub const MOVE_MIN_DELTA: u32 = 8;

/// How long the pointer must rest on a window before it takes focus.
pub const HOVER_FOCUS_DELAY: Duration = Duration::from_millis(150);

/// Minimum time before pointer may focus another window after pointer-driven focus.
pub const REFOCUS_COOLDOWN: Duration = Duration::ZERO;

/// Ignore hover during this window after an adapter-driven pointer warp.
pub const WARP_GUARD: Duration = Duration::from_millis(250);

/// Refuse pointer warp during this window after pointer-driven focus.
pub const FOCUS_GUARD: Duration = Duration::from_millis(500);

/// Quiet time after map/unmap before lifecycle changes are believed.
pub const LIFECYCLE_DEBOUNCE: Duration = Duration::from_millis(30);

/// How long an adapter trusts a per-window read it keeps between ticks without any event.
///
/// Once per interval every window is read again in full, which bounds how long a lost or
/// never-selected change goes unnoticed.
pub const SAFETY_REFRESH: Duration = Duration::from_secs(1);

/// How often an adapter polls the pointer while a drag is in progress.
pub const DRAG_POLL: Duration = Duration::from_millis(16);

/// Longest an idle observed session goes without reading the whole inventory: notifications
/// carry the changes, this only heals one the adapter missed.
pub const IDLE_SNAPSHOT_INTERVAL: Duration = Duration::from_secs(3);

/// Longest a window whose native read keeps failing stays held at its last known state; only
/// a read that is not coming back is released.
pub const STALE_HOLD_LIMIT: Duration = Duration::from_secs(10);

/// Attach attempts an observer gives an app whose notification registration is refused as
/// unsupported, before it stops trying that app.
pub const UNSUPPORTED_ATTACH_ATTEMPTS: u32 = 3;

/// First delay before an observer attaches again to an app that was not ready; it doubles
/// per further failure, up to [`RESYNC_PERIOD`].
pub const ATTACH_RETRY_BASE: Duration = Duration::from_millis(250);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observer_limits_keep_their_values() {
        assert_eq!(IDLE_SNAPSHOT_INTERVAL, Duration::from_secs(3));
        assert_eq!(STALE_HOLD_LIMIT, Duration::from_secs(10));
        assert_eq!(UNSUPPORTED_ATTACH_ATTEMPTS, 3);
    }
}
