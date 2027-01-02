// SPDX-License-Identifier: GPL-3.0-or-later
//! Every duration a backend's behaviour depends on, in one place.
//!
//! The constants are the platform-neutral defaults; [`BackendTimings`] groups them so a
//! [`SettlePolicy`](crate::SettlePolicy) can override one value where a platform fact demands
//! it, and says why. UI-only and application-loop durations stay in `tessera_core::timing`.

use std::time::Duration;
use tessera_core::backoff::{Backoff, BackoffPolicy};

/// Backoff for an application whose Accessibility window listing timed out.
pub const APP_READ_BACKOFF: BackoffPolicy = BackoffPolicy {
    threshold: 1,
    base: Duration::from_secs(5),
    max: Duration::from_secs(60),
};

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
/// How long one dial of a lost peer may hold the session tick that makes it.
pub const LINK_DIAL_LIMIT: Duration = Duration::from_secs(1);
/// How long a link must last before its loss starts the pace of the dials afresh. It is longer than
/// one command may take, so a peer that greets and then answers nothing is paced like an absent one.
pub const LINK_STEADY: Duration =
    IPC_COMMAND_DEADLINE.saturating_add(tessera_core::backoff::MAX_COOLDOWN);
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

/// Starts a new rest when its target changes and returns an unresolved rest's start time.
pub fn hover_candidate_since<T: PartialEq>(
    candidate: &mut Option<(T, std::time::Instant)>,
    resolved: &mut bool,
    target: T,
    now: std::time::Instant,
) -> Option<std::time::Instant> {
    match candidate {
        Some((current, since)) if *current == target => (!*resolved).then_some(*since),
        _ => {
            *candidate = Some((target, now));
            *resolved = false;
            None
        }
    }
}

/// Whether the pointer has settled long enough to enter a window.
/// A pointer sweeping across the screen reports nothing. Read the button only after the rest.
pub fn hover_rest_due(
    elapsed: Duration,
    settle: Duration,
    button_down: impl FnOnce() -> bool,
) -> bool {
    elapsed >= settle && !button_down()
}

/// Whether a hover has lasted long enough to focus its target.
pub fn hover_focus_due(elapsed: Duration, delay: Duration) -> bool {
    elapsed >= delay
}

/// Whether the pointer has stayed outside the post-warp hover guard.
pub fn pointer_warp_guard_elapsed(elapsed: Duration, guard: Duration) -> bool {
    elapsed >= guard
}

/// Whether a window may be refocused after the previous pointer-driven focus.
/// Re-focusing the same window never waits for the cooldown.
pub fn pointer_refocus_allowed(
    target: crate::WindowId,
    last_focus: Option<(crate::WindowId, std::time::Instant)>,
    now: std::time::Instant,
    cooldown: Duration,
) -> bool {
    last_focus.is_none_or(|(window, then)| {
        window == target || now.saturating_duration_since(then) >= cooldown
    })
}

/// When a pointer focus candidate may be focused, including a different-window cooldown.
pub fn pointer_focus_deadline(
    target: crate::WindowId,
    since: std::time::Instant,
    hover_delay: Duration,
    last_focus: Option<(crate::WindowId, std::time::Instant)>,
    cooldown: Duration,
) -> std::time::Instant {
    let due = since + hover_delay;
    last_focus.map_or(due, |(window, then)| {
        if window == target {
            due
        } else {
            due.max(then + cooldown)
        }
    })
}

/// Whether the pointer may move while no button is held.
pub fn pointer_warp_allowed(button_held: bool) -> bool {
    !button_held
}

#[cfg(test)]
mod pointer_focus_contract {
    use super::*;

    #[test]
    fn hover_candidate_starts_again_on_change_and_resolves_only_once() {
        let now = std::time::Instant::now();
        let mut candidate = None;
        let mut resolved = false;
        assert_eq!(
            hover_candidate_since(&mut candidate, &mut resolved, 1, now),
            None
        );
        assert_eq!(
            hover_candidate_since(&mut candidate, &mut resolved, 1, now),
            Some(now)
        );
        resolved = true;
        assert_eq!(
            hover_candidate_since(&mut candidate, &mut resolved, 1, now),
            None
        );
        let later = now + Duration::from_millis(1);
        assert_eq!(
            hover_candidate_since(&mut candidate, &mut resolved, 2, later),
            None
        );
        assert_eq!(
            hover_candidate_since(&mut candidate, &mut resolved, 2, later),
            Some(later)
        );
    }

    #[test]
    fn hover_focus_waits_until_delay() {
        let delay = Duration::from_millis(150);
        assert!(!hover_focus_due(delay - Duration::from_millis(1), delay));
        assert!(hover_focus_due(delay, delay));
    }

    #[test]
    fn hover_rest_uses_the_shared_delay_and_suppresses_a_held_button() {
        let settle = Duration::from_millis(60);
        let mut checked_button = false;
        assert!(!hover_rest_due(
            settle - Duration::from_millis(1),
            settle,
            || {
                checked_button = true;
                false
            }
        ));
        assert!(!checked_button, "do not inspect a button before settle");
        assert!(!hover_rest_due(settle, settle, || true));
        assert!(hover_rest_due(
            settle + Duration::from_millis(1),
            settle,
            || false
        ));
    }

    #[test]
    fn hover_and_refocus_guards_allow_only_at_or_after_their_deadline() {
        let guard = Duration::from_millis(250);
        assert!(!pointer_warp_guard_elapsed(
            guard - Duration::from_millis(1),
            guard
        ));
        assert!(pointer_warp_guard_elapsed(guard, guard));
        assert!(pointer_warp_guard_elapsed(
            guard + Duration::from_millis(1),
            guard
        ));

        let cooldown = Duration::from_millis(500);
        let start = std::time::Instant::now();
        let first = crate::WindowId::new(1);
        let second = crate::WindowId::new(2);
        assert!(pointer_refocus_allowed(first, None, start, cooldown));
        assert!(pointer_refocus_allowed(
            first,
            Some((first, start)),
            start,
            cooldown
        ));
        assert!(!pointer_refocus_allowed(
            second,
            Some((first, start)),
            start + cooldown - Duration::from_millis(1),
            cooldown
        ));
        assert!(pointer_refocus_allowed(
            second,
            Some((first, start)),
            start + cooldown,
            cooldown
        ));
        assert!(pointer_refocus_allowed(
            second,
            Some((first, start)),
            start + cooldown + Duration::from_millis(1),
            cooldown
        ));
    }

    #[test]
    fn refocus_deadline_delays_only_a_different_window() {
        let hover = Duration::from_millis(150);
        let cooldown = Duration::from_millis(400);
        let start = std::time::Instant::now();
        let first = crate::WindowId::new(1);
        let second = crate::WindowId::new(2);
        let last_focus = Some((first, start + Duration::from_millis(10)));
        let candidate = start + Duration::from_millis(20);
        assert_eq!(
            pointer_focus_deadline(first, candidate, hover, last_focus, cooldown),
            candidate + hover
        );
        assert_eq!(
            pointer_focus_deadline(second, candidate, hover, last_focus, cooldown),
            start + Duration::from_millis(410)
        );
    }

    #[test]
    fn warp_requires_the_button_to_be_up() {
        assert!(pointer_warp_allowed(false));
        assert!(!pointer_warp_allowed(true));
    }
}
/// The pause between two looks at a list a compositor writes back while a component is removed.
pub const REMOVAL_SETTLE_PAUSE: Duration = Duration::from_millis(50);
/// How long the answer of a desktop's settings about the component stays good: reading it starts a
/// process, and the tray asks at every tick.
pub const COMPONENT_LIST_RECHECK: Duration = Duration::from_secs(5);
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
    /// How long the pointer must rest on a window before it takes focus.
    pub hover_focus_delay: Duration,
    /// How long the pointer must stay put before the window counts as entered.
    /// This gives relayout a stable window to classify.
    pub hover_settle: Duration,
    /// Minimum time before the pointer may focus a different window.
    pub refocus_cooldown: Duration,
    /// Ignore hover for this long after a pointer warp.
    pub warp_guard: Duration,
    /// Refuse a pointer warp for this long after pointer-driven focus.
    pub focus_guard: Duration,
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
        hover_focus_delay: Duration::from_millis(150),
        hover_settle: Duration::from_millis(60),
        refocus_cooldown: Duration::ZERO,
        warp_guard: Duration::from_millis(250),
        focus_guard: Duration::from_millis(500),
    };
}

impl BackendTimings {
    /// Time allowed for an application's first or subsequent window listing.
    #[must_use]
    pub fn application_scan_budget(&self, listed: bool) -> Duration {
        if listed {
            Duration::from_millis(250)
        } else {
            Duration::from_secs(1)
        }
    }

    /// Records a timed-out read or clears the delay after an answer.
    #[must_use]
    pub fn application_read_backoff(
        &self,
        previous: Option<tessera_core::backoff::Backoff>,
        timed_out: bool,
        now: std::time::Instant,
    ) -> Option<tessera_core::backoff::Backoff> {
        timed_out.then(|| {
            let mut backoff = previous.unwrap_or_else(|| Backoff::with_policy(APP_READ_BACKOFF));
            backoff.record_failure(now);
            backoff
        })
    }

    /// A notification admits one read even while the application is cooling down.
    #[must_use]
    pub fn application_read_allowed(
        &self,
        heard: bool,
        backoff: Option<&tessera_core::backoff::Backoff>,
        now: std::time::Instant,
    ) -> bool {
        heard || backoff.is_none_or(|backoff| backoff.admit(now))
    }
}

#[cfg(test)]
mod application_scan_contract {
    use super::{BackendTimings, Duration};

    #[test]
    fn a_successful_first_listing_shortens_subsequent_scans() {
        let timing = BackendTimings::DEFAULT;
        assert_eq!(
            timing.application_scan_budget(false),
            Duration::from_secs(1)
        );
        assert_eq!(
            timing.application_scan_budget(true),
            Duration::from_millis(250)
        );
    }

    #[test]
    fn timed_out_reads_wait_unless_the_application_was_heard_and_recovery_clears_the_delay() {
        use std::time::Instant;
        let timing = BackendTimings::DEFAULT;
        let mut now = Instant::now();
        let mut backoff = timing.application_read_backoff(None, true, now);
        assert!(!timing.application_read_allowed(
            false,
            backoff.as_ref(),
            now + Duration::from_millis(4999)
        ));
        assert!(timing.application_read_allowed(true, backoff.as_ref(), now));
        now += Duration::from_secs(5);
        assert!(timing.application_read_allowed(false, backoff.as_ref(), now));
        backoff = timing.application_read_backoff(backoff, true, now);
        assert!(!timing.application_read_allowed(
            false,
            backoff.as_ref(),
            now + Duration::from_millis(9999)
        ));
        now += Duration::from_secs(10);
        assert!(timing.application_read_allowed(false, backoff.as_ref(), now));
        backoff = timing.application_read_backoff(backoff, false, now);
        assert!(timing.application_read_allowed(false, backoff.as_ref(), now));
    }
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
        assert_eq!(timings.hover_focus_delay, Duration::from_millis(150));
        assert_eq!(timings.hover_settle, Duration::from_millis(60));
        assert_eq!(timings.refocus_cooldown, Duration::ZERO);
        assert_eq!(timings.warp_guard, Duration::from_millis(250));
        assert_eq!(timings.focus_guard, Duration::from_millis(500));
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

/// Per-key retry state for transient failures and bounded permanent refusals.
#[derive(Debug)]
pub struct RetryBudget<K> {
    max_refusals: u32,
    failed: std::collections::HashMap<K, RetryFailure>,
}

#[derive(Debug)]
struct RetryFailure {
    refusals: u32,
    backoff: tessera_core::backoff::Backoff,
}

impl<K: Eq + std::hash::Hash> RetryBudget<K> {
    #[must_use]
    pub fn new(max_refusals: u32) -> Self {
        Self {
            max_refusals,
            failed: std::collections::HashMap::new(),
        }
    }

    fn admits(&self, failed: &RetryFailure, now: std::time::Instant) -> bool {
        failed.refusals < self.max_refusals && failed.backoff.admit(now)
    }

    #[must_use]
    pub fn should_try(&self, key: &K, now: std::time::Instant) -> bool {
        self.failed
            .get(key)
            .is_none_or(|failed| self.admits(failed, now))
    }

    #[must_use]
    pub fn due(&self, now: std::time::Instant) -> bool {
        self.failed.values().any(|failed| self.admits(failed, now))
    }

    pub fn record_failure(&mut self, key: K, refused: bool, now: std::time::Instant) {
        use tessera_core::backoff::{Backoff, BackoffPolicy};
        use tessera_core::ops::{ATTACH_RETRY_BASE, RESYNC_PERIOD};
        let failed = self.failed.entry(key).or_insert_with(|| RetryFailure {
            refusals: 0,
            backoff: Backoff::with_policy(BackoffPolicy {
                threshold: 1,
                base: ATTACH_RETRY_BASE,
                max: RESYNC_PERIOD,
            }),
        });
        if refused {
            failed.refusals += 1;
            failed.backoff = Backoff::with_policy(BackoffPolicy::fixed(RESYNC_PERIOD));
        }
        failed.backoff.record_failure(now);
    }

    pub fn record_success(&mut self, key: &K) {
        self.failed.remove(key);
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.failed.retain(|key, _| keep(key));
    }
}

#[cfg(test)]
mod retry_contract {
    use super::RetryBudget;
    use std::time::{Duration, Instant};

    #[test]
    fn observer_refusals_wait_and_exhaust_the_retry_budget() {
        let mut retry = RetryBudget::new(3);
        let mut now = Instant::now();
        assert!(retry.should_try(&7, now));
        retry.record_failure(7, false, now);
        assert!(!retry.should_try(&7, now + Duration::from_millis(249)));
        now += Duration::from_millis(250);
        assert!(retry.should_try(&7, now));
        assert!(retry.should_try(&7, now + Duration::from_millis(1)));
        for refusal in 1..=3 {
            retry.record_failure(7, true, now);
            assert!(!retry.should_try(&7, now + Duration::from_millis(9999)));
            now += Duration::from_secs(10);
            assert_eq!(retry.should_try(&7, now), refusal < 3);
            assert_eq!(
                retry.should_try(&7, now + Duration::from_millis(1)),
                refusal < 3
            );
        }
        assert!(retry.should_try(&8, now));
    }
}
