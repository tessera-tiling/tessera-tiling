// SPDX-License-Identifier: GPL-3.0-or-later
//! Window bookkeeping rules every adapter shares: which top-level windows are known (with the
//! enumeration-versus-destroy race closed) and when a periodic resync is due.

use std::collections::HashSet;
use std::fmt::Debug;
use std::hash::Hash;
use std::time::{Duration, Instant};

use crate::operation::Clock;

/// Top-level windows seen so far, keyed by the adapter's own window handle. A destroyed window
/// has no ancestor left to check, so a `Destroyed` event is only real when the handle was a
/// known top-level window.
///
/// An enumeration races the events: a window destroyed after the listing, but before
/// [`seed`](Self::seed), had its `Destroyed` discarded as unknown. A destroy event can precede
/// the window's teardown, so a liveness check alone cannot close the race. While an enumeration
/// is in flight the discarded handles are remembered as tombstones and `seed` refuses them.
#[derive(Debug)]
pub struct TopLevelTracker<K> {
    known: HashSet<K>,
    in_flight: usize,
    tombstones: HashSet<K>,
}

impl<K> Default for TopLevelTracker<K> {
    fn default() -> Self {
        Self {
            known: HashSet::new(),
            in_flight: 0,
            tombstones: HashSet::new(),
        }
    }
}

impl<K: Copy + Eq + Hash> TopLevelTracker<K> {
    /// Whether `window` is currently known as a live top-level window.
    #[must_use]
    pub fn is_known(&self, window: K) -> bool {
        self.known.contains(&window)
    }

    /// Whether at least one enumeration is currently in flight.
    #[must_use]
    pub fn in_flight(&self) -> bool {
        self.in_flight > 0
    }
    /// Marks an enumeration as started; MUST be called before listing windows and paired with
    /// exactly one [`seed`](Self::seed) or [`abort_enumeration`](Self::abort_enumeration).
    pub fn begin_enumeration(&mut self) {
        self.in_flight += 1;
    }

    /// Ends an enumeration that produced no windows to seed.
    pub fn abort_enumeration(&mut self) {
        self.finish_enumeration();
    }

    /// Ends an enumeration, recording the listed top-level windows that are still alive and were
    /// not reported destroyed or hidden since [`begin_enumeration`](Self::begin_enumeration).
    ///
    /// `is_alive` is a best-effort filter for windows already gone; it cannot see a window whose
    /// destruction is under way, which the tombstones cover.
    pub fn seed(
        &mut self,
        windows: impl IntoIterator<Item = K>,
        mut is_alive: impl FnMut(K) -> bool,
    ) {
        let tombstones = &self.tombstones;
        self.known.extend(
            windows
                .into_iter()
                .filter(|w| !tombstones.contains(w) && is_alive(*w)),
        );
        self.finish_enumeration();
    }

    fn finish_enumeration(&mut self) {
        self.in_flight = self.in_flight.saturating_sub(1);
        if self.in_flight == 0 {
            self.tombstones.clear();
        }
    }

    /// Records a window that became visible as a top-level window; true when it was not known.
    pub fn seen(&mut self, window: K) -> bool {
        self.known.insert(window)
    }

    /// Whether a destroy/hide of `window` is worth reporting; forgets it. Any window
    /// destroyed or hidden while an enumeration is in flight is tombstoned, known or not: the
    /// listing may predate the destroy.
    pub fn destroyed(&mut self, window: K) -> bool {
        if self.in_flight > 0 {
            self.tombstones.insert(window);
        }
        self.known.remove(&window)
    }
}

/// When an adapter's observer thread resyncs on its own: on request, and at least once per
/// period, time read from an injected [`Clock`].
#[derive(Clone, Copy, Debug)]
pub struct Heartbeat {
    period: Duration,
    last: Option<Instant>,
}

impl Heartbeat {
    /// Time between the unconditional resyncs of an observer thread; retries apps whose
    /// window system was not ready when they launched. The value is [`tessera_core::ops::RESYNC_PERIOD`].
    pub const RESYNC_PERIOD: Duration = tessera_core::ops::RESYNC_PERIOD;

    /// How long one wait of an observer thread lasts; bounds the latency of its stop and
    /// resync requests. The value is [`tessera_core::ops::OBSERVER_SLICE`].
    pub const OBSERVER_SLICE: Duration = tessera_core::ops::OBSERVER_SLICE;

    /// The heartbeat of an adapter's observer thread: [`RESYNC_PERIOD`](Self::RESYNC_PERIOD).
    #[must_use]
    pub const fn observer() -> Self {
        Self::new(Self::RESYNC_PERIOD)
    }

    /// A heartbeat whose first [`due`](Self::due) answers true and then waits `period`.
    #[must_use]
    pub const fn new(period: Duration) -> Self {
        Self { period, last: None }
    }

    /// Whether to resync now: `requested`, the first check, or a full period since the last
    /// resync. A due check restarts the period.
    pub fn due(&mut self, requested: bool, clock: &dyn Clock) -> bool {
        let now = clock.now();
        let elapsed = self
            .last
            .is_none_or(|last| now.saturating_duration_since(last) >= self.period);
        let due = requested || elapsed;
        if due {
            self.last = Some(now);
        }
        due
    }
}
