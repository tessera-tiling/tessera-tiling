// SPDX-License-Identifier: GPL-3.0-or-later
//! The one event pipeline of a session: numbering, backlog, loss, resync and the session epoch.
//!
//! A backend feeds the raw events its platform produced ([`EventPipeline::push`], or
//! [`EventPipeline::push_sequenced`] for a numbered stream) and returns [`EventPipeline::drain`]
//! from its tick. It never stamps an epoch itself: the pipeline owns it, bumps it on
//! [`EventPipeline::restart`], and puts it on every event that carries one.
//!
//! One rule, stated once: after any invalidation (a restart, a lost integration, a permission
//! change, a lost event) nothing mutates until a snapshot was read after it
//! ([`EventPipeline::mutations_allowed`], [`EventPipeline::snapshot_read`]).

use std::sync::{Mutex, MutexGuard, PoisonError};

use tessera_core::handle::SessionEpoch;

use crate::ResyncTracker;
use crate::events::gate::EventSequenceGap;
use crate::events::queue::EventQueue;
use crate::events::{BackendEvent, SessionInvalidation};

#[derive(Debug)]
struct State {
    backlog: EventQueue<BackendEvent>,
    epoch: SessionEpoch,
    /// The next number a numbered stream must deliver; the first of a stream is `1`.
    expected_seq: u64,
    /// An invalidation happened and no snapshot has been read since.
    awaiting_snapshot: bool,
    /// The invalidation behind `awaiting_snapshot` is still queued: a snapshot read now predates
    /// what the consumer was told, so it releases nothing.
    undelivered: bool,
}

impl State {
    fn invalidated(&mut self) {
        self.awaiting_snapshot = true;
        self.undelivered = true;
    }
}

/// Composes the backlog, the resync rule and the epoch of one session.
#[derive(Debug)]
pub struct EventPipeline {
    state: Mutex<State>,
    resync: ResyncTracker,
}

impl Default for EventPipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl EventPipeline {
    /// A pipeline at the initial epoch, holding nothing and awaiting nothing.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: Mutex::new(State {
                backlog: EventQueue::new(BackendEvent::eviction),
                epoch: SessionEpoch::initial(),
                expected_seq: 1,
                awaiting_snapshot: false,
                undelivered: false,
            }),
            resync: ResyncTracker::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The epoch of the session now.
    #[must_use]
    pub fn epoch(&self) -> SessionEpoch {
        self.lock().epoch
    }

    /// Takes one event in. A full backlog drops what it can give up, and a loss is an
    /// invalidation: nothing mutates until a snapshot is read.
    pub fn push(&self, event: BackendEvent) {
        let mut state = self.lock();
        if state.backlog.push(event) {
            state.invalidated();
        }
    }

    /// Takes one event of a numbered stream in. An event out of order is dropped and reported:
    /// events between the two numbers may be lost, so the loss is queued as an invalidation.
    ///
    /// # Errors
    /// The number is not the one expected. Only a real gap moves the expectation forward; a
    /// replay never rewinds it.
    pub fn push_sequenced(&self, seq: u64, event: BackendEvent) -> Result<(), EventSequenceGap> {
        let mut state = self.lock();
        if seq != state.expected_seq {
            let gap = EventSequenceGap {
                expected_seq: state.expected_seq,
                observed_seq: seq,
            };
            if seq > state.expected_seq {
                state.expected_seq = seq.saturating_add(1);
            }
            state.backlog.mark_lost();
            state.invalidated();
            return Err(gap);
        }
        state.expected_seq = seq.saturating_add(1);
        if state.backlog.push(event) {
            state.invalidated();
        }
        Ok(())
    }

    /// Reports that what the session knew can no longer be trusted, without a new epoch (a lost
    /// integration, a permission change, a lost event).
    pub fn invalidate(&self, reason: SessionInvalidation) {
        let mut state = self.lock();
        let epoch = state.epoch;
        state.invalidated();
        state
            .backlog
            .push(BackendEvent::SessionInvalidated { epoch, reason });
    }

    /// The window system or the compositor restarted: a new epoch, a new stream, and nothing of
    /// the previous one survives. Queues the [`SessionInvalidation::SessionRestarted`] that leads
    /// the next drain.
    pub fn restart(&self) {
        let mut state = self.lock();
        state.epoch = state
            .epoch
            .next_after(0)
            .expect("the epoch space is not exhausted");
        state.expected_seq = 1;
        state.backlog.clear();
        state.invalidated();
        let epoch = state.epoch;
        state.backlog.push(BackendEvent::SessionInvalidated {
            epoch,
            reason: SessionInvalidation::SessionRestarted,
        });
    }

    /// A complete snapshot was read. A failed read validates nothing: never call this for one.
    pub fn snapshot_read(&self) {
        self.resync.snapshot_read();
        let mut state = self.lock();
        if !state.undelivered {
            state.awaiting_snapshot = false;
        }
    }

    /// Whether the session may mutate a window: false from an invalidation until a snapshot is
    /// read after it.
    #[must_use]
    pub fn mutations_allowed(&self) -> bool {
        !self.lock().awaiting_snapshot
    }

    /// The events to return from a tick, oldest first: a loss leads as an invalidation, and the
    /// release owed after a snapshot leads the events that followed it.
    #[must_use]
    pub fn drain(&self) -> Vec<BackendEvent> {
        self.deliver(self.take_queued())
    }

    /// The queued events, oldest first, with a loss turned into the invalidation that stands in
    /// for it. For a backend that adds the events of one pass to them before it
    /// [`deliver`](Self::deliver)s the lot.
    #[must_use]
    pub fn take_queued(&self) -> Vec<BackendEvent> {
        let mut state = self.lock();
        let epoch = state.epoch;
        BackendEvent::from_drained(epoch, state.backlog.drain())
    }

    /// Hands `events` to the application: the release owed after a snapshot leads them, and an
    /// invalidation among them is owed the next snapshot.
    #[must_use]
    pub fn deliver(&self, events: Vec<BackendEvent>) -> Vec<BackendEvent> {
        let mut state = self.lock();
        let epoch = state.epoch;
        state.undelivered = false;
        if events
            .iter()
            .any(|event| matches!(event, BackendEvent::SessionInvalidated { .. }))
        {
            state.awaiting_snapshot = true;
        }
        drop(state);
        self.resync.drained(epoch, events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::queue::EVENT_QUEUE_LIMIT;
    use tessera_core::layout::WindowId;

    fn appeared(id: u64) -> BackendEvent {
        BackendEvent::WindowAppeared(WindowId::new(id))
    }

    fn invalidation(events: &[BackendEvent]) -> Option<SessionInvalidation> {
        events.iter().find_map(|event| match event {
            BackendEvent::SessionInvalidated { reason, .. } => Some(*reason),
            _ => None,
        })
    }

    #[test]
    fn events_leave_in_the_order_they_arrived() {
        let pipeline = EventPipeline::new();
        pipeline.push(appeared(1));
        pipeline.push(appeared(2));
        assert_eq!(pipeline.drain(), [appeared(1), appeared(2)]);
        assert!(pipeline.drain().is_empty());
        assert!(pipeline.mutations_allowed());
    }

    #[test]
    fn a_gap_drops_the_event_leads_a_loss_and_gates_mutations() {
        let pipeline = EventPipeline::new();
        pipeline.push_sequenced(1, appeared(1)).unwrap();
        let gap = pipeline.push_sequenced(3, appeared(3)).unwrap_err();
        assert_eq!((gap.expected_seq, gap.observed_seq), (2, 3));
        assert!(!pipeline.mutations_allowed());
        let drained = pipeline.drain();
        assert_eq!(invalidation(&drained), Some(SessionInvalidation::EventLoss));
        assert!(
            !drained.contains(&appeared(3)),
            "the out-of-order event is dropped"
        );
        // The expectation moved past the gap; a replay never rewinds it.
        pipeline.push_sequenced(4, appeared(4)).unwrap();
        assert!(pipeline.push_sequenced(2, appeared(2)).is_err());
        pipeline.push_sequenced(5, appeared(5)).unwrap();
    }

    #[test]
    fn an_overflowing_backlog_is_a_loss_that_gates_mutations() {
        let pipeline = EventPipeline::new();
        for id in 0..=EVENT_QUEUE_LIMIT as u64 {
            pipeline.push(appeared(id));
        }
        assert!(!pipeline.mutations_allowed());
        assert_eq!(
            invalidation(&pipeline.drain()),
            Some(SessionInvalidation::EventLoss)
        );
    }

    #[test]
    fn a_restart_bumps_the_epoch_and_leads_the_next_drain() {
        let pipeline = EventPipeline::new();
        let before = pipeline.epoch();
        pipeline.push(appeared(1));
        pipeline.restart();
        assert!(pipeline.epoch() > before);
        assert!(!pipeline.mutations_allowed());
        let drained = pipeline.drain();
        assert_eq!(
            drained,
            [BackendEvent::SessionInvalidated {
                epoch: pipeline.epoch(),
                reason: SessionInvalidation::SessionRestarted,
            }],
            "the previous stream does not survive"
        );
        // A new stream numbers from 1 again.
        pipeline.push_sequenced(1, appeared(9)).unwrap();
    }

    #[test]
    fn mutations_wait_for_a_snapshot_read_after_the_invalidation() {
        let pipeline = EventPipeline::new();
        pipeline.invalidate(SessionInvalidation::IntegrationLost);
        assert!(!pipeline.mutations_allowed());
        // A snapshot read before the invalidation reached the consumer releases nothing...
        pipeline.snapshot_read();
        assert!(!pipeline.mutations_allowed());
        let first = pipeline.drain();
        assert_eq!(
            invalidation(&first),
            Some(SessionInvalidation::IntegrationLost)
        );
        assert!(!pipeline.mutations_allowed());
        // ...one read after the delivery does, and the release leads the next drain.
        pipeline.snapshot_read();
        assert!(pipeline.mutations_allowed());
        let epoch = pipeline.epoch();
        assert_eq!(
            pipeline.drain(),
            [BackendEvent::SnapshotReady { epoch, sequence: 1 }]
        );
    }
}
