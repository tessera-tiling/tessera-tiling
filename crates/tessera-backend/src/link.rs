// SPDX-License-Identifier: GPL-3.0-or-later
//! Observe changes to the identity of a window system.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use tessera_core::backoff::{Backoff, BackoffPolicy, MAX_COOLDOWN};

use crate::events::SessionInvalidation;
use crate::operation::Clock;
use crate::timing::LINK_STEADY;
use crate::{
    BackendError, BackendEvent, BackendTick, HeldDrags, IpcFault, ObservationFailure, Snapshot,
    SnapshotCache,
};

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

/// Gives the answer of a first dial, or dials once more in the version the peer named, when that
/// version is still accepted. Never a third time.
pub fn redial_at_accepted_version<T, E>(
    first: Result<T, E>,
    accepted: &[u32],
    named: impl FnOnce(&E) -> Option<u32>,
    again: impl FnOnce(u32) -> Result<T, E>,
) -> Result<T, E> {
    match first {
        Err(error) => match named(&error).filter(|version| accepted.contains(version)) {
            Some(version) => again(version),
            None => Err(error),
        },
        answered => answered,
    }
}

/// Why a dial of a compositor peer failed, as far as the pace of the next one is concerned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DialFailure {
    SocketAbsent,
    Disconnected,
    Io,
    Timeout,
    /// The peer's one controller slot is taken: a daemon that died frees it.
    Contended,
    /// Any other refusal, which waiting will not change.
    Refused,
}

impl DialFailure {
    /// Counts the failure in `backoff`: an absent, dropped, silent or taken peer is retried at a
    /// growing pace, and a refusal cools down for the longest time at once.
    pub fn record(self, backoff: &mut Backoff, now: Instant) {
        if self == Self::Refused {
            *backoff = Backoff::with_policy(BackoffPolicy::fixed(MAX_COOLDOWN));
        }
        backoff.record_failure(now);
    }
}

/// What one [`RedialPace::dial`] ended in.
#[derive(Debug, Eq, PartialEq)]
pub enum Redial<T> {
    /// The link is up again.
    Connected(T),
    /// Still down: why the last dial failed, and how long until the next one may run.
    Down { detail: String, retry_in: Duration },
}

/// Dials a lost peer again from a loop that must never sleep: at most one dial per call, and none
/// before the backoff allows. The pace is the core's default circuit: the delay doubles from its
/// base up to its cap, and it never gives up, because a peer that comes back has to be found
/// whenever it does. A refusal will not change by waiting a little, so it goes straight to the cap.
/// A link that ends before [`LINK_STEADY`] counts as one more failed dial.
#[derive(Debug, Default)]
pub struct RedialPace(Mutex<Pace>);

#[derive(Debug, Default)]
struct Pace {
    backoff: Backoff,
    last_error: String,
    /// When the link of the last dial came up.
    up_since: Option<Instant>,
}

impl RedialPace {
    /// The instant the next dial may run, once dials have failed; `None` while no wait is due.
    pub fn not_before(&self) -> Option<Instant> {
        let pace = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        pace.backoff.next_at().filter(|_| pace.up_since.is_none())
    }

    /// The instant the next dial is due: `now` while no wait is.
    pub fn due(&self, now: Instant) -> Instant {
        self.not_before().unwrap_or(now)
    }

    /// One `dial` of a link that is down, unless the backoff says it is too soon. `failure` names
    /// what a failed dial means for the pace of the next one. The pause runs from the end of the
    /// dial, so a dial that takes long still leaves the loop its time.
    pub fn dial<T, E: std::fmt::Display>(
        &self,
        clock: &dyn Clock,
        dial: impl FnOnce() -> Result<T, E>,
        failure: impl FnOnce(&E) -> DialFailure,
    ) -> Redial<T> {
        let mut pace = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut now = clock.now();
        if let Some(up_since) = pace.up_since.take() {
            if now.saturating_duration_since(up_since) >= LINK_STEADY {
                *pace = Pace::default();
            } else {
                DialFailure::Disconnected.record(&mut pace.backoff, now);
                pace.last_error = IpcFault::Disconnected.to_string();
            }
        }
        if pace.backoff.admit(now) {
            let dialed = dial();
            now = clock.now();
            match dialed {
                Ok(link) => {
                    pace.up_since = Some(now);
                    return Redial::Connected(link);
                }
                Err(error) => {
                    failure(&error).record(&mut pace.backoff, now);
                    pace.last_error = error.to_string();
                }
            }
        }
        Redial::Down {
            detail: pace.last_error.clone(),
            retry_in: pace
                .backoff
                .next_at()
                .map_or(Duration::ZERO, |at| at.saturating_duration_since(now)),
        }
    }
}

/// Suspends a session whose link is down. The first call of an outage drops the held drags,
/// since the drag end that would release them cannot come; every call drops the cached
/// inventory, which the lost peer can no longer vouch for. Returns whether this was the first.
pub fn suspend_for_loss<T>(
    suspended: &AtomicBool,
    held: &mut HeldDrags<T>,
    inventory: &SnapshotCache,
) -> bool {
    let first = !suspended.swap(true, Ordering::AcqRel);
    if first {
        held.clear();
    }
    inventory.clear();
    first
}

/// What the drains of a session with a compositor peer owe the application about its link: a
/// restart before the events of a changed epoch, and one loss per disconnection.
#[derive(Debug, Default)]
pub struct SessionWatch {
    epochs: Mutex<IdentityWatch<u64>>,
    lost: AtomicBool,
    /// Set by a loss until the next epoch is seen: the loss already told the application the
    /// session ended, so that epoch is not announced as a restart too.
    loss_announced: AtomicBool,
}

impl SessionWatch {
    /// Records the epoch of a drain; `Some(SessionRestarted)` when it changed with no loss
    /// announced since.
    pub fn drained(&self, epoch: u64) -> Option<SessionInvalidation> {
        self.epochs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .observe(epoch)
            .filter(|_| !self.loss_announced.swap(false, Ordering::AcqRel))
    }

    /// `Some(IntegrationLost)` the first time the link is found down, until it is up again.
    pub fn lose(&self) -> Option<SessionInvalidation> {
        if self.lost.swap(true, Ordering::AcqRel) {
            return None;
        }
        self.loss_announced.store(true, Ordering::Release);
        Some(SessionInvalidation::IntegrationLost)
    }

    /// Records that the link is up, so its next loss is announced.
    pub fn restore(&self) {
        self.lost.store(false, Ordering::Release);
    }
}

/// Runs one tick over a link to a compositor peer that can drop. `relink` brings the link up,
/// or answers the outage to report, after adding what it owes the application to the events;
/// `read` reads the inventory; `connected` says whether the link held.
///
/// The peer's end can be noticed only after the events were drained, so the read is what finds
/// the link gone. That is the same loss, handled in this tick (once) and keeping the events,
/// instead of a snapshot failure the application would count towards giving up.
pub fn tick_across_loss(
    cache: &SnapshotCache,
    mut events: Vec<BackendEvent>,
    mut relink: impl FnMut(&mut Vec<BackendEvent>) -> Result<(), ObservationFailure>,
    mut read: impl FnMut() -> Result<Snapshot, BackendError>,
    connected: impl Fn() -> bool,
) -> Result<BackendTick, BackendError> {
    let mut retried = false;
    loop {
        if let Err(failure) = relink(&mut events) {
            return Ok(BackendTick {
                events,
                snapshot: None,
                no_inventory: false,
                failures: vec![failure],
            });
        }
        let tick = cache.tick_with(|| Ok(events), &mut read)?;
        if retried || tick.snapshot.is_some() || connected() {
            return Ok(tick);
        }
        retried = true;
        events = tick.events;
    }
}

#[cfg(test)]
mod tests;
