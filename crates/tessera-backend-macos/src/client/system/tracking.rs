// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-window read bookkeeping of the Accessibility client: the last state read from each
//! window, standing in while a busy app's reads fail, and the bounded observer attach retries.

use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::hash::Hash;

use std::time::Instant;

use tessera_backend::{ReadFailure, WindowId};
use tessera_core::backoff::{Backoff, BackoffPolicy};
use tessera_core::ops::{ATTACH_RETRY_BASE, RESYNC_PERIOD};

/// What one inventory read of a tracked window settled on.
#[derive(Debug, PartialEq, Eq)]
pub enum Settled<S> {
    /// The read succeeded.
    Fresh(S),
    /// The read failed but the window lives: its last known state stands in.
    Stale(S),
    /// The window's handle is gone: stop tracking it.
    Gone,
    /// The read failed and no earlier read succeeded: nothing to report.
    Unread,
}

/// The last state read from each tracked window, and which windows stand on it
/// because their latest read failed.
///
/// A busy app times attribute reads out while its window lives. Dropping the
/// window from the inventory makes the consumer forget what it holds for the
/// window (user-floating mark, geometry), so a live window keeps its last read.
#[derive(Debug)]
pub struct LastKnown<S> {
    states: HashMap<WindowId, S>,
    stale: HashSet<WindowId>,
}

impl<S> Default for LastKnown<S> {
    fn default() -> Self {
        Self {
            states: HashMap::new(),
            stale: HashSet::new(),
        }
    }
}

impl<S: Clone> LastKnown<S> {
    /// Settles one read of window `id`, deciding by [`ReadFailure`].
    pub fn settle<E: Debug>(
        &mut self,
        id: WindowId,
        read: Result<S, E>,
        classify: impl FnOnce(&E) -> ReadFailure,
        is_gone: impl FnOnce() -> bool,
    ) -> Settled<S> {
        match read {
            Ok(state) => {
                self.states.insert(id, state.clone());
                self.stale.remove(&id);
                Settled::Fresh(state)
            }
            Err(error) => {
                match classify(&error) {
                    ReadFailure::Gone => {
                        self.forget(id);
                        return Settled::Gone;
                    }
                    ReadFailure::Transient => {}
                    ReadFailure::Other => {
                        if is_gone() {
                            self.forget(id);
                            return Settled::Gone;
                        }
                    }
                }
                match self.states.get(&id) {
                    Some(state) => {
                        tracing::debug!(window = ?id, ?error, "window read failed; keeping the last known state");
                        self.stale.insert(id);
                        Settled::Stale(state.clone())
                    }
                    None => {
                        tracing::warn!(window = ?id, ?error, "window read failed; window left out of the inventory");
                        Settled::Unread
                    }
                }
            }
        }
    }

    /// Marks `id` stale or fresh without a read (e.g. its owner's window list could not be read).
    pub fn set_stale(&mut self, id: WindowId, stale: bool) {
        if stale {
            self.stale.insert(id);
        } else {
            self.stale.remove(&id);
        }
    }

    /// The windows whose last state stands in for a read that failed.
    #[must_use]
    pub fn stale(&self) -> HashSet<WindowId> {
        self.stale.clone()
    }

    /// Stops remembering `id`.
    pub fn forget(&mut self, id: WindowId) {
        self.states.remove(&id);
        self.stale.remove(&id);
    }

    /// The last state kept for `id`.
    #[must_use]
    pub fn get(&self, id: WindowId) -> Option<S> {
        self.states.get(&id).cloned()
    }

    /// Keeps only the states of the ids `keep` accepts.
    pub fn retain(&mut self, mut keep: impl FnMut(WindowId) -> bool) {
        self.states.retain(|id, _| keep(*id));
        self.stale.retain(|id| keep(*id));
    }
}

/// Bounded retry budget per key (e.g. observer attach retries on permanent refusal),
/// spaced by the core backoff.
#[derive(Debug)]
pub struct RetryBudget<K> {
    max_refusals: u32,
    failed: HashMap<K, Failed>,
}

#[derive(Debug)]
struct Failed {
    refusals: u32,
    backoff: Backoff,
}

impl<K: Eq + Hash> RetryBudget<K> {
    /// A retry budget allowing up to `max_refusals` refusals per key.
    #[must_use]
    pub fn new(max_refusals: u32) -> Self {
        Self {
            max_refusals,
            failed: HashMap::new(),
        }
    }

    fn admits(&self, failed: &Failed, now: Instant) -> bool {
        failed.refusals < self.max_refusals && failed.backoff.admit(now)
    }

    /// Whether `key` has budget left and its delay is over.
    #[must_use]
    pub fn should_try(&self, key: &K, now: Instant) -> bool {
        self.failed
            .get(key)
            .is_none_or(|failed| self.admits(failed, now))
    }

    /// Whether a key that failed may be tried again.
    #[must_use]
    pub fn due(&self, now: Instant) -> bool {
        self.failed.values().any(|failed| self.admits(failed, now))
    }

    /// Records one failure of `key`. A `refused` one spends its budget and waits a whole
    /// [`RESYNC_PERIOD`]; any other (the app is not ready) only waits, from [`ATTACH_RETRY_BASE`].
    pub fn record_failure(&mut self, key: K, refused: bool, now: Instant) {
        let failed = self.failed.entry(key).or_insert_with(|| Failed {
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

    /// Forgets the failures of `key`.
    pub fn record_success(&mut self, key: &K) {
        self.failed.remove(key);
    }

    /// Keeps only the keys `keep` accepts (e.g. still-running pids).
    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.failed.retain(|key, _| keep(key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    enum ErrKind {
        Transient,
        Gone,
        Other,
    }

    fn classify(err: &ErrKind) -> ReadFailure {
        match err {
            ErrKind::Transient => ReadFailure::Transient,
            ErrKind::Gone => ReadFailure::Gone,
            ErrKind::Other => ReadFailure::Other,
        }
    }

    fn id(n: u64) -> WindowId {
        WindowId::new(n)
    }

    #[test]
    fn retry_budget_stops_after_max_attempts_and_resets_when_pruned() {
        let mut budget = RetryBudget::new(3);
        let mut now = Instant::now();
        for _ in 0..3 {
            assert!(budget.should_try(&7, now));
            budget.record_failure(7, true, now);
            assert!(
                !budget.should_try(&7, now),
                "a refusal waits for the resync"
            );
            now += RESYNC_PERIOD;
        }
        assert!(!budget.should_try(&7, now));
        assert!(!budget.due(now), "a spent budget asks for no retry");
        assert!(budget.should_try(&8, now));

        budget.retain(|&pid| pid != 7);
        assert!(budget.should_try(&7, now));
    }

    #[test]
    fn an_app_that_is_not_ready_is_tried_again_after_a_short_doubling_delay() {
        let mut budget = RetryBudget::new(3);
        let mut now = Instant::now();
        let mut delay = ATTACH_RETRY_BASE;
        for _ in 0..8 {
            budget.record_failure(7, false, now);
            assert!(!budget.due(now + delay - std::time::Duration::from_millis(1)));
            now += delay;
            assert!(budget.due(now) && budget.should_try(&7, now));
            delay = (delay * 2).min(RESYNC_PERIOD);
        }
        assert_eq!(delay, RESYNC_PERIOD, "no slower than the resync");
        budget.record_success(&7);
        assert!(!budget.due(now));
    }

    #[test]
    fn last_known_transient_keeps_state_without_probing_and_marks_stale() {
        let mut last = LastKnown::default();
        assert_eq!(
            last.settle(id(1), Ok::<_, ErrKind>("A"), classify, || false),
            Settled::Fresh("A")
        );
        assert!(last.stale().is_empty());

        let settled = last.settle(id(1), Err(ErrKind::Transient), classify, || {
            panic!("transient failure must not probe")
        });
        assert_eq!(settled, Settled::Stale("A"));
        assert_eq!(last.stale(), HashSet::from([id(1)]));

        assert_eq!(
            last.settle(id(1), Ok("B"), classify, || false),
            Settled::Fresh("B")
        );
        assert!(last.stale().is_empty());
    }

    #[test]
    fn last_known_gone_forgets_state_and_clears_stale() {
        let mut last = LastKnown::default();
        last.settle(id(1), Ok::<_, ErrKind>("A"), classify, || false);
        last.settle(id(1), Err(ErrKind::Transient), classify, || false);

        let gone = last.settle(id(1), Err(ErrKind::Gone), classify, || {
            panic!("gone failure must not probe")
        });
        assert_eq!(gone, Settled::Gone);
        assert!(last.get(id(1)).is_none());
        assert!(last.stale().is_empty());
        assert_eq!(
            last.settle(id(1), Err(ErrKind::Transient), classify, || false),
            Settled::Unread
        );
    }

    #[test]
    fn last_known_other_probes_element_and_retain_prunes() {
        let mut last = LastKnown::default();
        last.settle(id(1), Ok::<_, ErrKind>("A"), classify, || false);
        assert_eq!(
            last.settle(id(1), Err(ErrKind::Other), classify, || false),
            Settled::Stale("A")
        );
        assert_eq!(
            last.settle(id(1), Err(ErrKind::Other), classify, || true),
            Settled::Gone
        );

        last.settle(id(2), Ok::<_, ErrKind>("B"), classify, || false);
        last.retain(|_| false);
        assert_eq!(
            last.settle(id(2), Err(ErrKind::Transient), classify, || false),
            Settled::Unread
        );
    }
}
