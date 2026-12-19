// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the link between a backend and the integration it talks to, and how a restart
//! is noticed.
//!
//! [`IntegrationLink`] is a pure state machine: time enters as an [`Instant`] argument, and the
//! reconnect delay comes from the shared [`BackoffPolicy`], so no backend keeps its own sleep or
//! redial loop. [`RestartDetector`] is what each platform implements to say that the window
//! system restarted; [`IdentityWatch`] is the edge detector most of them need.

use std::time::{Duration, Instant};

use tessera_core::backoff::{Backoff, BackoffPolicy};
use tessera_core::handle::SessionEpoch;

use crate::events::SessionInvalidation;

/// Where the link stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LinkState {
    /// A connection attempt may be made or is in flight.
    Connecting,
    /// The peer answered; its session is `epoch`.
    Up(SessionEpoch),
    /// The peer is alive but must not be talked to (a locked screen, a paused integration).
    Suspended,
    /// The link failed; the next attempt is admitted at `retry_at`.
    Down { retry_at: Instant },
}

/// The link of one backend session.
#[derive(Clone, Debug)]
pub struct IntegrationLink {
    state: LinkState,
    backoff: Backoff,
}

impl IntegrationLink {
    /// A link that has not connected yet, retrying by `policy`.
    #[must_use]
    pub fn new(policy: BackoffPolicy) -> Self {
        Self {
            state: LinkState::Connecting,
            backoff: Backoff::with_policy(policy),
        }
    }

    #[must_use]
    pub const fn state(&self) -> LinkState {
        self.state
    }

    /// Whether an attempt may start at `now`: not while the link is up or suspended, and not
    /// before the backoff admits one.
    #[must_use]
    pub fn may_attempt(&self, now: Instant) -> bool {
        match self.state {
            LinkState::Connecting => true,
            LinkState::Down { retry_at } => now >= retry_at,
            LinkState::Up(_) | LinkState::Suspended => false,
        }
    }

    /// How long until the next attempt is admitted; `None` when none is pending.
    #[must_use]
    pub fn retry_in(&self, now: Instant) -> Option<Duration> {
        match self.state {
            LinkState::Down { retry_at } => Some(retry_at.saturating_duration_since(now)),
            LinkState::Connecting | LinkState::Up(_) | LinkState::Suspended => None,
        }
    }

    /// The peer answered: the link is up on `epoch` and the failure count starts over.
    pub fn connected(&mut self, epoch: SessionEpoch) {
        self.backoff.record_success();
        self.state = LinkState::Up(epoch);
    }

    /// An attempt failed, or the link dropped: down until the backoff admits another attempt.
    pub fn failed(&mut self, now: Instant) {
        self.backoff.record_failure(now);
        self.state = LinkState::Down {
            retry_at: self.backoff.next_at().unwrap_or(now),
        };
    }

    /// Stops talking to a live peer. A suspended link is not down: nothing failed, and no
    /// backoff accrues.
    pub fn suspend(&mut self) {
        self.state = LinkState::Suspended;
    }

    /// Talks to the peer again: a new attempt is due at once.
    pub fn resume(&mut self) {
        if self.state == LinkState::Suspended {
            self.state = LinkState::Connecting;
        }
    }

    /// The invalidation the link's last transition owes the session, if any: a link that went
    /// down lost its integration.
    #[must_use]
    pub const fn lost(previous: LinkState, now: LinkState) -> Option<SessionInvalidation> {
        match (previous, now) {
            (LinkState::Up(_), LinkState::Down { .. }) => {
                Some(SessionInvalidation::IntegrationLost)
            }
            _ => None,
        }
    }
}

/// How a platform says the window system restarted.
///
/// X11 watches the window that `_NET_SUPPORTING_WM_CHECK` names, Windows the shell's
/// `TaskbarCreated` message, KWin and GNOME an accepted `Hello`, macOS the observer's teardown.
/// The contract defines only the outcome.
pub trait RestartDetector {
    /// Looks at the platform once. `Some` is a new session: the caller restarts its pipeline.
    fn poll(&mut self) -> Option<SessionInvalidation>;
}

/// Edge detector over an identity the platform keeps while the same window system runs.
///
/// The first identity seen is the baseline; a different one later is a restart.
#[derive(Clone, Debug)]
pub struct IdentityWatch<T> {
    seen: Option<T>,
}

impl<T: PartialEq> IdentityWatch<T> {
    #[must_use]
    pub const fn new() -> Self {
        Self { seen: None }
    }

    /// Records `identity`; `Some(SessionRestarted)` when it differs from the one before.
    pub fn observe(&mut self, identity: T) -> Option<SessionInvalidation> {
        let restarted = self.seen.as_ref().is_some_and(|seen| *seen != identity);
        self.seen = Some(identity);
        restarted.then_some(SessionInvalidation::SessionRestarted)
    }
}

impl<T: PartialEq> Default for IdentityWatch<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: Duration = Duration::from_millis(100);

    fn policy() -> BackoffPolicy {
        BackoffPolicy {
            threshold: 1,
            base: STEP,
            max: STEP * 4,
        }
    }

    fn epoch(n: u64) -> SessionEpoch {
        SessionEpoch::from_raw(n).unwrap()
    }

    #[test]
    fn a_new_link_may_attempt_at_once_and_an_up_link_may_not() {
        let now = Instant::now();
        let mut link = IntegrationLink::new(policy());
        assert!(link.may_attempt(now));
        link.connected(epoch(2));
        assert_eq!(link.state(), LinkState::Up(epoch(2)));
        assert!(!link.may_attempt(now));
    }

    #[test]
    fn failures_back_off_by_the_shared_policy_and_a_connection_starts_over() {
        let t0 = Instant::now();
        let mut link = IntegrationLink::new(policy());
        link.failed(t0);
        assert_eq!(link.retry_in(t0), Some(STEP));
        assert!(!link.may_attempt(t0 + STEP / 2));
        assert!(link.may_attempt(t0 + STEP));
        let t1 = t0 + STEP;
        link.failed(t1);
        assert_eq!(link.retry_in(t1), Some(STEP * 2));
        link.failed(t1 + STEP * 2);
        link.failed(t1 + STEP * 4);
        assert_eq!(
            link.retry_in(t1 + STEP * 4),
            Some(STEP * 4),
            "capped at the policy maximum"
        );
        link.connected(epoch(1));
        link.failed(t1);
        assert_eq!(
            link.retry_in(t1),
            Some(STEP),
            "a connection resets the backoff"
        );
    }

    #[test]
    fn a_suspended_link_accrues_no_backoff_and_resumes_at_once() {
        let now = Instant::now();
        let mut link = IntegrationLink::new(policy());
        link.connected(epoch(1));
        link.suspend();
        assert_eq!(link.state(), LinkState::Suspended);
        assert!(!link.may_attempt(now));
        assert_eq!(link.retry_in(now), None);
        link.resume();
        assert!(link.may_attempt(now));
        link.failed(now);
        assert_eq!(link.retry_in(now), Some(STEP));
    }

    #[test]
    fn only_an_up_link_that_goes_down_lost_its_integration() {
        let now = Instant::now();
        let up = LinkState::Up(epoch(1));
        let down = LinkState::Down { retry_at: now };
        assert_eq!(
            IntegrationLink::lost(up, down),
            Some(SessionInvalidation::IntegrationLost)
        );
        assert_eq!(IntegrationLink::lost(LinkState::Connecting, down), None);
        assert_eq!(IntegrationLink::lost(up, LinkState::Suspended), None);
    }

    #[test]
    fn a_changed_identity_is_a_restart_and_the_first_one_is_not() {
        let mut watch = IdentityWatch::new();
        assert_eq!(watch.observe(0x40_u64), None);
        assert_eq!(watch.observe(0x40), None);
        assert_eq!(
            watch.observe(0x52),
            Some(SessionInvalidation::SessionRestarted)
        );
        assert_eq!(watch.observe(0x52), None);
    }
}
