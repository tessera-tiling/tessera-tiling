// SPDX-License-Identifier: GPL-3.0-or-later
//! The bounded event queue every session drains from.
//!
//! A session must never grow its backlog without limit, and it must never lose the events that
//! change what a window is. The queue therefore gives up one queued event when a new one arrives
//! at the bound, the one its [`Eviction`] policy names, and reports the loss as the
//! [`Slot::Lost`] that leads the next drain: a loss invalidates the snapshot and suspends
//! mutations until the session resnapshots. What a loss costs is the consumer's call; the
//! queue only counts it.
//!
//! The way out of that suspension is [`ResyncTracker`]: the application resumes only on the
//! `SnapshotReady` a session sends after a snapshot, and only the session can tell.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

use tessera_core::handle::SessionEpoch;

use crate::events::BackendEvent;

/// The most events one session may hold.
pub const EVENT_QUEUE_LIMIT: usize = 4096;

/// How willingly a full backlog gives up a queued event for a new one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Eviction {
    /// Goes first: the oldest such event makes room.
    First,
    /// Goes only when nothing queued goes first: a fact no resnapshot can recover.
    LastResort,
    /// Stays whatever happens: the backlog grows past the bound instead.
    Never,
}

impl Eviction {
    /// Selects loss order for events whose recovery depends on a fresh snapshot.
    #[must_use]
    pub const fn by_resync_recoverability(resync_recovers: bool) -> Self {
        if resync_recovers {
            Self::First
        } else {
            Self::LastResort
        }
    }
}

/// One entry of a drained backlog.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Slot<E> {
    /// A queued event.
    Event(E),
    /// `dropped` events did not fit the bound since the previous drain: each arrival at a full
    /// backlog made another event give way or, for an event that never does, grew the backlog
    /// past its bound. The consumer has to recover what the backlog could not keep. Always the
    /// first slot of a drain.
    Lost { dropped: usize },
}

/// A bounded backlog of events: an arrival at a full one is a loss, counted for the next drain,
/// and the event its policy names gives way to it.
#[derive(Debug)]
pub struct EventQueue<E> {
    events: VecDeque<E>,
    dropped: usize,
    eviction: fn(&E, &E) -> Eviction,
}

impl<E> EventQueue<E> {
    /// An empty queue. At the bound, `eviction(queued, incoming)` says how willingly each queued
    /// event gives way to the `incoming` one.
    #[must_use]
    pub fn new(eviction: fn(&E, &E) -> Eviction) -> Self {
        Self {
            events: VecDeque::new(),
            dropped: 0,
            eviction,
        }
    }

    /// Adds `event`, newest last. Returns whether the backlog was full: then the oldest
    /// [`Eviction::First`] event goes, else the oldest [`Eviction::LastResort`] one, else nothing
    /// and the backlog grows past its bound. The loss is counted either way.
    pub fn push(&mut self, event: E) -> bool {
        let full = self.events.len() >= EVENT_QUEUE_LIMIT;
        if full {
            self.dropped += 1;
            if let Some(index) = self.victim(&event) {
                self.events.remove(index);
            }
        }
        self.events.push_back(event);
        full
    }

    fn victim(&self, incoming: &E) -> Option<usize> {
        let mut last_resort = None;
        for (index, queued) in self.events.iter().enumerate() {
            match (self.eviction)(queued, incoming) {
                Eviction::First => return Some(index),
                Eviction::LastResort => {
                    last_resort.get_or_insert(index);
                }
                Eviction::Never => {}
            }
        }
        last_resort
    }

    /// Counts one loss that happened outside the backlog (a side list that overflowed).
    pub fn mark_lost(&mut self) {
        self.dropped += 1;
    }

    /// Takes the backlog, oldest first, led by the loss since the last drain, if any.
    pub fn drain(&mut self) -> impl Iterator<Item = Slot<E>> {
        let lost = std::mem::take(&mut self.dropped);
        (lost > 0)
            .then_some(Slot::Lost { dropped: lost })
            .into_iter()
            .chain(self.events.drain(..).map(Slot::Event))
    }

    /// Forgets the backlog and the loss it carried.
    pub fn clear(&mut self) {
        self.events.clear();
        self.dropped = 0;
    }

    /// The newest queued event.
    #[must_use]
    pub fn last(&self) -> Option<&E> {
        self.events.back()
    }

    /// The events waiting to be drained.
    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Whether the queue holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Whether a loss waits for the next drain.
    #[must_use]
    pub fn overflowed(&self) -> bool {
        self.dropped > 0
    }
}

/// What a session owes the application after it reported a
/// [`BackendEvent::SessionInvalidated`].
///
/// The application stops dispatching on an invalidation and resumes on a
/// [`BackendEvent::SnapshotReady`], which only the session can send, and only once an
/// inventory was read after the invalidation. Every driver that can report one, whatever
/// the cause, owns a tracker and routes its snapshots and its drains through it.
#[derive(Debug, Default)]
pub struct ResyncTracker {
    state: Mutex<Resync>,
}

#[derive(Debug, Default)]
struct Resync {
    phase: Phase,
    /// Sequence of the last release.
    sequence: u64,
}

/// What the application is owed.
#[derive(Debug, Default, Eq, PartialEq)]
enum Phase {
    #[default]
    Settled,
    /// An invalidation was delivered and no snapshot has been read since.
    Invalidated,
    /// A snapshot settled it: the release leads the next drain.
    Due,
}

impl ResyncTracker {
    /// A complete snapshot was read. A failed read validates nothing: never call this for one.
    pub fn snapshot_read(&self) {
        let mut resync = self.lock();
        if resync.phase == Phase::Invalidated {
            resync.phase = Phase::Due;
        }
    }

    /// The events a drain is about to return: the release owed, if any, leads them (all that
    /// follows came after its snapshot), and an invalidation among them is owed the next one.
    #[must_use]
    pub fn drained(&self, epoch: SessionEpoch, mut events: Vec<BackendEvent>) -> Vec<BackendEvent> {
        let mut resync = self.lock();
        if resync.phase == Phase::Due {
            resync.phase = Phase::Settled;
            resync.sequence += 1;
            let sequence = resync.sequence;
            events.insert(0, BackendEvent::SnapshotReady { epoch, sequence });
        }
        if events
            .iter()
            .any(|event| matches!(event, BackendEvent::SessionInvalidated { .. }))
        {
            resync.phase = Phase::Invalidated;
        }
        events
    }

    fn lock(&self) -> MutexGuard<'_, Resync> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod eviction_tests {
    use super::Eviction;

    #[test]
    fn resnapshot_recoverability_defines_eviction_order() {
        assert_eq!(Eviction::by_resync_recoverability(true), Eviction::First);
        assert_eq!(
            Eviction::by_resync_recoverability(false),
            Eviction::LastResort
        );
    }
}
