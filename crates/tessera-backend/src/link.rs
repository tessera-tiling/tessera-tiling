// SPDX-License-Identifier: GPL-3.0-or-later
//! Observe changes to the identity of a window system.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use tessera_core::backoff::{Backoff, BackoffPolicy, MAX_COOLDOWN};

use crate::events::SessionInvalidation;
use crate::{HeldDrags, SnapshotCache};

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Snapshot, WindowId};
    use tessera_core::WorkspaceId;
    use tessera_core::geometry::Rect;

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

    #[test]
    fn one_loss_is_announced_and_stands_for_the_next_restart() {
        let watch = SessionWatch::default();
        assert_eq!(watch.drained(1), None);
        assert_eq!(
            watch.drained(2),
            Some(SessionInvalidation::SessionRestarted)
        );
        assert_eq!(watch.lose(), Some(SessionInvalidation::IntegrationLost));
        assert_eq!(watch.lose(), None);
        watch.restore();
        assert_eq!(watch.drained(3), None);
        assert_eq!(
            watch.drained(4),
            Some(SessionInvalidation::SessionRestarted)
        );
        assert_eq!(watch.lose(), Some(SessionInvalidation::IntegrationLost));
    }

    #[test]
    fn only_a_refusal_cools_down_at_once() {
        let now = Instant::now();
        let after = |failure: DialFailure| {
            let mut backoff = Backoff::default();
            failure.record(&mut backoff, now);
            backoff.next_at()
        };
        assert_eq!(after(DialFailure::Refused), Some(now + MAX_COOLDOWN));
        for transient in [
            DialFailure::SocketAbsent,
            DialFailure::Disconnected,
            DialFailure::Io,
            DialFailure::Timeout,
            DialFailure::Contended,
        ] {
            assert!(after(transient).is_none_or(|at| at < now + MAX_COOLDOWN));
        }
    }

    #[test]
    fn a_named_accepted_version_is_dialed_once_more() {
        let mut dials = Vec::new();
        let mut dial = |first: Result<u32, u32>| {
            redial_at_accepted_version(
                first,
                &[8, 9],
                |named| Some(*named),
                |version| {
                    dials.push(version);
                    Err(version)
                },
            )
        };
        assert_eq!(dial(Ok(1)), Ok(1));
        assert_eq!(dial(Err(7)), Err(7));
        // The second answer stands, even when it names an accepted version again.
        assert_eq!(dial(Err(8)), Err(8));
        assert_eq!(dials, [8]);
    }

    #[test]
    fn the_first_loss_of_an_outage_drops_the_held_drags_once() {
        let suspended = AtomicBool::new(false);
        let cache = SnapshotCache::new();
        let mut held = HeldDrags::default();
        held.hold(WindowId::new(1), ());
        let screen = Rect::new(0, 0, 1920, 1080).expect("screen");
        let read = Snapshot {
            screen,
            active_window: None,
            windows: Vec::new(),
            workspace: WorkspaceId::new(0),
            workspaces: vec![WorkspaceId::new(0)],
            elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
            workspace_names: vec![String::new()],
            workspace_keys: Vec::new(),
            outputs: Vec::new(),
        };
        cache
            .tick_with(|| Ok(Vec::new()), || Ok(read))
            .expect("the inventory is read");
        assert!(!cache.is_empty());
        assert!(suspend_for_loss(&suspended, &mut held, &cache));
        assert!(held.windows().is_empty());
        assert!(cache.is_empty(), "the lost peer's inventory is dropped");
        held.hold(WindowId::new(2), ());
        assert!(!suspend_for_loss(&suspended, &mut held, &cache));
        assert_eq!(held.windows().len(), 1);
    }
}
