// SPDX-License-Identifier: GPL-3.0-or-later
//! The events a drain hands over or keeps for the next one, and its per-drain bookkeeping.

use super::*;

impl SessionInner {
    /// Hands the events and diagnostics retained since the last drain to a new one.
    pub(crate) fn begin_drain(&mut self) -> EventDrain {
        EventDrain {
            events: self.take_retained_events(),
            failures: std::mem::take(&mut self.observation_failures),
            ..EventDrain::default()
        }
    }

    /// Settles a finished drain. A drain that fails partway keeps every staged
    /// event, so a retry cannot silently drop state the core still needs. A
    /// finished one hands over its events, led by the snapshot release the
    /// application is owed after an invalidation.
    pub(crate) fn end_drain(
        &mut self,
        drain: EventDrain,
        result: Result<(), BackendError>,
    ) -> Result<Vec<BackendEvent>, BackendError> {
        self.restore_drain_failures(drain.failures);
        match result {
            Ok(()) => Ok(self.pipeline.deliver(drain.events)),
            Err(error) => {
                self.keep_events(drain.events);
                Err(error)
            }
        }
    }

    /// Queues `events` for the next delivery; past the bound the queue gives
    /// one up by its policy and counts the loss.
    pub(crate) fn keep_events(&mut self, events: impl IntoIterator<Item = BackendEvent>) {
        for event in events {
            self.pipeline.push(event);
        }
    }

    /// The events kept for the next delivery, led by the invalidation a loss
    /// since the last take turns into.
    #[doc(hidden)]
    pub fn take_retained_events(&mut self) -> Vec<BackendEvent> {
        self.pipeline.take_queued()
    }

    /// The kept events as the application receives them, without a drain.
    pub(crate) fn take_deliverable_events(&mut self) -> Vec<BackendEvent> {
        let events = self.take_retained_events();
        self.pipeline.deliver(events)
    }
}

impl EventDrain {
    /// Keeps a failed step with the stage it carries; the events the drain
    /// already collected stay.
    pub(crate) fn record_stage(&mut self, result: Result<(), ObservationFailure>) {
        if let Err(failure) = result {
            self.failures.push(failure);
        }
    }

    pub(crate) fn on_button_press(&mut self, detail: u8) {
        self.button_mask |= button_mask_for_detail(detail);
    }

    pub(crate) fn on_button_release(&mut self, detail: u8) {
        self.button_mask &= !button_mask_for_detail(detail);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failure(detail: &str) -> ObservationFailure {
        ObservationFailure {
            stage: ObservationStage::EventDrain,
            detail: detail.to_owned(),
        }
    }

    #[test]
    fn a_drain_that_fails_partway_keeps_its_events_for_the_retry() {
        let mut inner = SessionInner::default();
        inner.pipeline.push(BackendEvent::OutputsChanged);
        let mut drain = inner.begin_drain();
        assert!(
            inner.pipeline.take_queued().is_empty(),
            "the drain owns what it took"
        );
        drain.events.push(BackendEvent::KeyboardLayoutChanged);
        drain.failures.push(failure("refresh"));

        let result = inner.end_drain(
            drain,
            Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowObserve,
                "closed",
            )),
        );

        assert!(result.is_err());
        let retry = inner.begin_drain();
        assert_eq!(
            retry.events,
            [
                BackendEvent::OutputsChanged,
                BackendEvent::KeyboardLayoutChanged
            ],
            "nothing the failed drain staged is lost, in arrival order"
        );
        assert_eq!(retry.failures, [failure("refresh")]);
    }

    #[test]
    fn a_finished_drain_hands_its_events_back_and_keeps_none() {
        let mut inner = SessionInner::default();
        let mut drain = inner.begin_drain();
        drain.events.push(BackendEvent::OutputsChanged);
        inner
            .observation_failures
            .push(failure("staged while draining"));
        drain.failures.push(failure("drained"));

        let events = inner.end_drain(drain, Ok(())).expect("the drain succeeded");

        assert_eq!(events, [BackendEvent::OutputsChanged]);
        assert!(inner.pipeline.take_queued().is_empty());
        assert_eq!(
            inner.observation_failures,
            [failure("drained"), failure("staged while draining")],
            "the failures the drain took go back in front of the ones staged meanwhile"
        );
    }

    #[test]
    fn a_full_backlog_drops_its_oldest_frame_update_for_a_critical_event_and_reports_the_loss() {
        let mut inner = SessionInner::default();
        let frame = |id: u64| BackendEvent::WindowFrameChanged {
            window: WindowId::new(id),
            frame: tessera_core::geometry::Rect::new(0, 0, 10, 10).expect("valid frame"),
        };
        let gone = BackendEvent::WindowDisappeared(WindowId::new(u64::MAX));
        let limit = tessera_backend::EVENT_QUEUE_LIMIT as u64;
        inner.keep_events((0..limit).map(frame).chain([gone]));

        let events = inner.take_deliverable_events();

        assert_eq!(events.len(), tessera_backend::EVENT_QUEUE_LIMIT + 1);
        assert!(matches!(
            events.first(),
            Some(BackendEvent::SessionInvalidated { .. })
        ));
        assert!(!events.contains(&frame(0)), "the oldest went first");
        assert_eq!(events.last(), Some(&gone), "the critical event is kept");
    }

    #[test]
    fn a_backlog_past_its_bound_is_reported_as_an_invalidation_owing_a_snapshot() {
        let mut inner = SessionInner::default();
        // A destroyed window is never given up, so the backlog outgrows its bound.
        inner.keep_events(
            (0..=tessera_backend::EVENT_QUEUE_LIMIT as u64)
                .map(|id| BackendEvent::WindowDisappeared(WindowId::new(id))),
        );

        let events = inner.take_deliverable_events();

        assert_eq!(events.len(), tessera_backend::EVENT_QUEUE_LIMIT + 2);
        assert!(
            matches!(
                events.first(),
                Some(BackendEvent::SessionInvalidated {
                    reason: tessera_backend::SessionInvalidation::EventLoss,
                    ..
                })
            ),
            "the loss leads the events: {:?}",
            events.first()
        );
        inner.pipeline.snapshot_read();
        let drain = inner.begin_drain();
        let next = inner.end_drain(drain, Ok(())).unwrap();
        assert!(
            matches!(next.first(), Some(BackendEvent::SnapshotReady { .. })),
            "the next drain after a snapshot releases the application: {next:?}"
        );
    }
}
