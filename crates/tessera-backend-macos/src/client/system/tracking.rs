// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-window read bookkeeping of the Accessibility client: the last state read from each
//! window, standing in while a busy app's reads fail, and the bounded observer attach retries.

use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::hash::Hash;

use tessera_backend::{ReadFailure, WindowId};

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

/// Bounded retry budget per key (e.g. observer attach retries on permanent refusal).
#[derive(Debug)]
pub struct RetryBudget<K> {
    max_attempts: u32,
    attempts: HashMap<K, u32>,
}

impl<K: Eq + Hash> RetryBudget<K> {
    /// A retry budget allowing up to `max_attempts` recorded failures per key.
    #[must_use]
    pub fn new(max_attempts: u32) -> Self {
        Self {
            max_attempts,
            attempts: HashMap::new(),
        }
    }

    /// Whether `key` has remaining retry budget.
    #[must_use]
    pub fn should_try(&self, key: &K) -> bool {
        self.attempts
            .get(key)
            .is_none_or(|n| *n < self.max_attempts)
    }

    /// Records one failure against `key`'s budget.
    pub fn record_failure(&mut self, key: K) {
        *self.attempts.entry(key).or_default() += 1;
    }

    /// Keeps only the keys `keep` accepts (e.g. still-running pids).
    pub fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.attempts.retain(|key, _| keep(key));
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
        for _ in 0..3 {
            assert!(budget.should_try(&7));
            budget.record_failure(7);
        }
        assert!(!budget.should_try(&7));
        assert!(budget.should_try(&8));

        budget.retain(|&pid| pid != 7);
        assert!(budget.should_try(&7));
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
