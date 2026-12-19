// SPDX-License-Identifier: GPL-3.0-or-later
//! The bounded, filtering queue between an adapter's event producer thread and the session that
//! drains it.
//!
//! An adapter that observes its system on a thread of its own (Win32 hooks) pushes raw events
//! here. What those events mean for the window inventory is decided once, in this module: which
//! window a `Destroyed` may name, which event is a window's appearance, which repeats collapse,
//! which events survive a full queue, and how a window whose title is not yet readable is
//! announced later instead of lost. The adapter keeps only the platform reads: it decides what
//! each raw callback is and answers the eligibility questions.
//!
//! Pattern: strategy through [`SinkEvent`]: the adapter's event type says how it classifies
//! itself, the sink owns every rule that follows from the classification.

use std::hash::Hash;
use std::mem::DropGuard;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tessera_core::rules::Eligibility;

use crate::events::queue::{EVENT_QUEUE_LIMIT, EventQueue, Eviction, Slot};
use crate::tracker::TopLevelTracker;

/// What an event says about the life of one top-level window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lifecycle<K> {
    /// The window was shown: it appears.
    Shown(K),
    /// The shell showed a cloaked window again: it appears unless it was already announced.
    Uncloaked(K),
    /// The window's title changed: its appearance when it was not announced yet, else metadata.
    Renamed(K),
    /// The window left (destroyed, hidden or cloaked): a leave is real only for a window seen as
    /// a top-level one, because a destroyed window has no ancestor left to check.
    Left(K),
    /// Anything else: forwarded as it is.
    Other,
}

/// An adapter event the [`EventSink`] can filter, coalesce and evict.
pub trait SinkEvent: Clone + PartialEq {
    /// The adapter's window handle.
    type Key: Copy + Eq + Hash;

    /// What the event says about its window's life.
    fn lifecycle(&self) -> Lifecycle<Self::Key>;

    /// The event that announces `window`'s appearance.
    fn shown(window: Self::Key) -> Self;

    /// A burst of this event for one window is one pending event: only the last one matters.
    fn coalesces(&self) -> bool;

    /// The event owed exactly once, which a resync cannot recover and which therefore outlives
    /// any other event when the queue is full.
    fn survives_flood(&self) -> bool;

    /// What a drained loss becomes.
    fn lost() -> Self;
}

fn eviction<E: SinkEvent>(queued: &E, _incoming: &E) -> Eviction {
    Eviction::by_resync_recoverability(!queued.survives_flood())
}

/// Woken after the sink queues an event: a readiness-driven adapter's wake signal (the Win32
/// hook thread's `SetEvent`). Plain function-shaped so any adapter fits without a new trait.
type Waker = Arc<dyn Fn() + Send + Sync>;

/// Events waiting for the next drain; shared by the producer thread and the session.
pub struct EventSink<E: SinkEvent> {
    events: Mutex<EventQueue<E>>,
    known: Mutex<TopLevelTracker<E::Key>>,
    /// Windows that qualify but whose title did not answer: see [`defer`](Self::defer).
    undecided: Mutex<Vec<(E::Key, E)>>,
    /// Woken after an event is queued, so a readiness-driven loop sleeps instead of polling.
    /// A readiness-driven adapter installs its wake signal here; polled adapters leave it empty
    /// and lose nothing.
    waker: Mutex<Option<Waker>>,
}

impl<E: SinkEvent> Default for EventSink<E> {
    fn default() -> Self {
        Self {
            events: Mutex::new(EventQueue::new(eviction::<E>)),
            known: Mutex::default(),
            undecided: Mutex::default(),
            waker: Mutex::default(),
        }
    }
}

/// Locks `mutex`, taking it over from a thread that panicked while holding it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<E: SinkEvent> EventSink<E> {
    /// Lists the top-level windows and seeds the tracker with them. Destroys discarded as
    /// unknown while the listing is in flight are tombstoned, because a destroy event can
    /// precede the window's teardown and a window being destroyed can still pass a liveness
    /// check.
    ///
    /// # Errors
    /// The error of `list`; nothing is seeded then.
    pub fn enumerate<H: Copy, Err>(
        &self,
        list: impl FnOnce() -> Result<Vec<H>, Err>,
        id_of: impl Fn(H) -> E::Key,
        is_live: impl FnMut(E::Key) -> bool,
    ) -> Result<Vec<H>, Err> {
        lock(&self.known).begin_enumeration();
        // Dropping the guard without dismissing it (an error return or a panic while listing or
        // checking liveness) aborts the enumeration, so the in-flight count cannot leak.
        let guard = DropGuard::new(&self.known, |known| lock(known).abort_enumeration());
        let handles = list()?;
        // Dismiss only once seed completes: a panic in `is_live` must still abort on drop.
        lock(&self.known).seed(handles.iter().copied().map(id_of), is_live);
        DropGuard::dismiss(guard);
        Ok(handles)
    }

    fn forget_deferred(&self, window: E::Key) {
        lock(&self.undecided).retain(|&(waiting, _)| waiting != window);
    }

    /// Runs `waker` after every queued event, so a readiness-driven caller that sleeps on its own
    /// end wakes for the drain. Replaces any previous waker; the sink itself never blocks on it.
    pub fn set_waker(&self, waker: impl Fn() + Send + Sync + 'static) {
        *lock(&self.waker) = Some(Arc::new(waker));
    }

    /// Queues `event` unless its window's life makes it noise.
    pub fn push(&self, event: E) {
        let lifecycle = event.lifecycle();
        if let Lifecycle::Left(window) = lifecycle {
            self.forget_deferred(window);
        }
        let event = {
            let mut known = lock(&self.known);
            match lifecycle {
                Lifecycle::Shown(window) => {
                    known.seen(window);
                    event
                }
                // The Show of a window the shell cloaked announced nothing, so its uncloak is the
                // appearance; a window already known was announced.
                Lifecycle::Uncloaked(window) if !known.seen(window) => return,
                // A title may arrive after the Show: the first renaming of a window the sink
                // does not know is its appearance, a later one only its metadata.
                Lifecycle::Renamed(window) if known.seen(window) => E::shown(window),
                // Only a window seen as top-level can leave as one; the rest are children. A
                // cloaked window leaves like a destroyed one, so its later hide/destroy is
                // dropped as unknown rather than reported twice.
                Lifecycle::Left(window) if !known.destroyed(window) => return,
                _ => event,
            }
        };
        // A window announced by this event no longer waits to be announced by its deferred one.
        if let Lifecycle::Shown(window) | Lifecycle::Uncloaked(window) = event.lifecycle() {
            self.forget_deferred(window);
        }
        let mut events = lock(&self.events);
        // A drag floods LOCATIONCHANGE and a terminal its title; one pending event per window is
        // enough.
        if event.coalesces() && events.last() == Some(&event) {
            return;
        }
        events.push(event);
        // Drained below the events lock: a waker that drains the sink must not deadlock on it.
        let waker = lock(&self.waker).clone();
        drop(events);
        if let Some(waker) = waker {
            waker();
        }
    }

    /// Empties the queue; a loss becomes [`SinkEvent::lost`].
    pub fn take(&self) -> Vec<E> {
        lock(&self.events)
            .drain()
            .map(|slot| match slot {
                Slot::Event(event) => event,
                Slot::Lost { .. } => E::lost(),
            })
            .collect()
    }

    /// Remembers `event` of `window`, whose title could not be read, to report when a later
    /// [`settle`](Self::settle) finds the window manageable. One entry per window: the first
    /// event is the one that announces it. A full list loses the entry and asks for a resync.
    pub fn defer(&self, window: E::Key, event: E) {
        let mut undecided = lock(&self.undecided);
        if undecided.iter().any(|&(known, _)| known == window) {
            return;
        }
        if undecided.len() >= EVENT_QUEUE_LIMIT {
            drop(undecided);
            lock(&self.events).mark_lost();
        } else {
            undecided.push((window, event));
        }
    }

    /// Asks `eligibility` again about every deferred window: manageable ones are pushed as the
    /// event that was deferred, rejected (or gone) ones are forgotten, undecided ones wait for
    /// the next call.
    pub fn settle(&self, mut eligibility: impl FnMut(E::Key) -> Eligibility) {
        let waiting = lock(&self.undecided).clone();
        for (window, event) in waiting {
            // No lock held: the answer may take the 50 ms of a busy window.
            let verdict = eligibility(window);
            let mut undecided = lock(&self.undecided);
            // Gone from the list: announced by another path or destroyed while we asked.
            let Some(at) = undecided.iter().position(|&(waiting, _)| waiting == window) else {
                continue;
            };
            match verdict {
                Eligibility::Undecided => {}
                Eligibility::Ineligible(_) => {
                    undecided.remove(at);
                }
                Eligibility::Manageable => {
                    undecided.remove(at);
                    drop(undecided);
                    self.push(event);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Window = u64;
    const A: Window = 0xA;
    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Ev {
        Shown(Window),
        Lost,
    }

    impl SinkEvent for Ev {
        type Key = Window;

        fn lifecycle(&self) -> Lifecycle<Window> {
            match *self {
                Self::Shown(window) => Lifecycle::Shown(window),
                Self::Lost => Lifecycle::Other,
            }
        }

        fn shown(window: Window) -> Self {
            Self::Shown(window)
        }

        fn coalesces(&self) -> bool {
            false
        }

        fn survives_flood(&self) -> bool {
            false
        }

        fn lost() -> Self {
            Self::Lost
        }
    }

    type Sink = EventSink<Ev>;

    #[test]
    fn a_panic_in_the_liveness_check_releases_the_enumeration() {
        let sink = Sink::default();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = sink.enumerate(
                || Ok::<_, ()>(vec![A]),
                |window| window,
                |_| panic!("is_live failed"),
            );
        }));
        assert!(result.is_err());
        let mut known = lock(&sink.known);
        assert!(!known.destroyed(7), "no enumeration in flight");
        known.begin_enumeration();
        known.seed([7], |_| true);
        assert!(known.destroyed(7), "no tombstone leaked");
    }

    #[test]
    fn a_panic_while_listing_releases_the_enumeration() {
        let sink = Sink::default();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = sink.enumerate(
                || -> Result<Vec<Window>, ()> { panic!("list failed") },
                |window| window,
                |_| true,
            );
        }));
        assert!(result.is_err());
        let mut known = lock(&sink.known);
        assert!(!known.destroyed(7), "no enumeration in flight");
        known.begin_enumeration();
        known.seed([7], |_| true);
        assert!(known.destroyed(7), "no tombstone leaked");
    }

    #[test]
    fn overlapping_enumerations_each_release_their_own_hold() {
        let sink = Sink::default();
        let listed = |ids: Vec<Window>| move || Ok::<_, ()>(ids);
        let outer = sink.enumerate(
            || {
                let inner = sink.enumerate(listed(vec![1]), |window| window, |_| true);
                assert!(inner.is_ok());
                // Outer enumeration still in flight: a destroy is tombstoned and refuses its seed.
                assert!(!lock(&sink.known).destroyed(2));
                lock(&sink.known).seed([2], |_| true);
                Ok::<Vec<Window>, ()>(Vec::new())
            },
            |window| window,
            |_| true,
        );
        assert!(outer.is_ok());
        assert!(!lock(&sink.known).destroyed(2));
        // Both ended: a destroy now leaves no tombstone for a later enumeration.
        assert!(!lock(&sink.known).destroyed(3));
        assert!(
            sink.enumerate(listed(vec![3]), |window| window, |_| true)
                .is_ok()
        );
        assert!(lock(&sink.known).destroyed(3));
    }
}
