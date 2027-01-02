// SPDX-License-Identifier: GPL-3.0-or-later
//! The event gate, through the public API: sequence order, gaps, backlog overflow and frames.

use tessera_backend::{
    EVENT_QUEUE_LIMIT, EventEffect, EventGate, EventSequenceGap, Intake, SequencedEvent,
};
use tessera_core::geometry::Rect;

#[derive(Debug, Eq, PartialEq)]
struct Event {
    seq: u64,
    effect: EventEffect,
}

impl SequencedEvent for Event {
    fn seq(&self) -> u64 {
        self.seq
    }

    fn effect(&self) -> EventEffect {
        self.effect
    }
}

fn event(seq: u64) -> Event {
    with(seq, EventEffect::Other)
}

fn with(seq: u64, effect: EventEffect) -> Event {
    Event { seq, effect }
}

fn rect(x: i32) -> Rect {
    Rect::new(x, 0, 10, 10).expect("a rectangle with area")
}

fn drained(gate: &mut EventGate<Event>) -> Vec<u64> {
    gate.drain()
        .into_iter()
        .filter_map(|slot| match slot {
            tessera_backend::Slot::Event(event) => Some(event.seq),
            tessera_backend::Slot::Lost { .. } => None,
        })
        .collect()
}

#[test]
fn events_in_order_are_drained_in_order_once() {
    let mut gate = EventGate::new();
    for seq in 1..=3 {
        assert_eq!(gate.ingest(event(seq)), Ok(Intake::Queued));
    }
    assert!(!gate.resnapshot_required());
    assert_eq!(drained(&mut gate), [1, 2, 3]);
    assert!(gate.drain().is_empty());
}

#[test]
fn a_gap_is_an_error_that_drops_the_event_and_demands_a_resnapshot() {
    let mut gate = EventGate::new();
    gate.ingest(event(1)).expect("in order");
    assert_eq!(
        gate.ingest(event(3)),
        Err(EventSequenceGap {
            expected_seq: 2,
            observed_seq: 3,
        })
    );
    assert!(gate.resnapshot_required());
    // The expectation moved past the gap.
    assert_eq!(gate.ingest(event(4)), Ok(Intake::Queued));
    use tessera_backend::Slot;
    assert_eq!(
        gate.drain(),
        [
            Slot::Event(event(1)),
            Slot::Lost { dropped: 1 },
            Slot::Event(event(4))
        ]
    );
}

#[test]
fn a_replay_never_rewinds_the_expectation() {
    let mut gate = EventGate::new();
    gate.ingest(event(1)).expect("in order");
    gate.ingest(event(2)).expect("in order");
    assert_eq!(
        gate.ingest(event(1)),
        Err(EventSequenceGap {
            expected_seq: 3,
            observed_seq: 1,
        })
    );
    assert!(gate.resnapshot_required());
    assert_eq!(gate.ingest(event(3)), Ok(Intake::Queued));
    assert_eq!(drained(&mut gate), [1, 2, 3]);
}

#[test]
fn the_end_of_the_number_line_saturates_instead_of_wrapping() {
    let mut gate = EventGate::new();
    assert!(gate.ingest(event(u64::MAX)).is_err());
    assert!(gate.resnapshot_required());
    assert_eq!(gate.ingest(event(u64::MAX)), Ok(Intake::Queued));
}

#[test]
fn each_effect_changes_only_what_it_names() {
    let mut gate = EventGate::new();
    let frame = |seq, window, frame| with(seq, EventEffect::Frame { window, frame });

    gate.ingest(frame(1, 7, Some(rect(1)))).expect("in order");
    assert_eq!(gate.frame(7), Some(rect(1)));
    // A frame without area teaches nothing.
    gate.ingest(frame(2, 7, None)).expect("in order");
    assert_eq!(gate.frame(7), Some(rect(1)));
    gate.ingest(event(3)).expect("in order");
    assert_eq!(gate.frame(7), Some(rect(1)));
    assert!(!gate.resnapshot_required());

    gate.ingest(with(4, EventEffect::Disappeared { window: 7 }))
        .expect("in order");
    assert_eq!(gate.frame(7), None);
    assert!(!gate.resnapshot_required());

    gate.ingest(with(5, EventEffect::Invalidated))
        .expect("in order");
    assert!(gate.resnapshot_required());
}

#[test]
fn a_frame_reply_supersedes_only_frames_received_before_it_for_its_window() {
    let mut gate = EventGate::new();
    let frame = |seq, window, x| {
        with(
            seq,
            EventEffect::Frame {
                window,
                frame: Some(rect(x)),
            },
        )
    };
    use tessera_backend::Slot;
    gate.ingest(frame(1, 7, 1)).unwrap();
    gate.ingest(frame(2, 8, 2)).unwrap();
    gate.ingest(event(3)).unwrap();
    gate.accept_frame_reply(7, rect(3));
    assert_eq!(gate.frame(7), Some(rect(3)));
    gate.ingest(frame(4, 7, 4)).unwrap();
    assert_eq!(
        gate.drain(),
        [
            Slot::Event(frame(2, 8, 2)),
            Slot::Event(event(3)),
            Slot::Event(frame(4, 7, 4)),
        ]
    );
    assert_eq!(gate.frame(7), Some(rect(4)));
    gate.restart(false);
    gate.ingest(frame(1, 7, 5)).unwrap();
    assert_eq!(drained(&mut gate), [1]);
    assert_eq!(gate.frame(7), Some(rect(5)));
}

#[test]
fn a_full_backlog_drops_the_oldest_and_demands_a_resnapshot() {
    let mut gate = EventGate::new();
    let limit = EVENT_QUEUE_LIMIT as u64;
    for seq in 1..=limit {
        assert_eq!(gate.ingest(event(seq)), Ok(Intake::Queued));
    }
    assert!(!gate.resnapshot_required());
    assert_eq!(gate.ingest(event(limit + 1)), Ok(Intake::Overflowed));
    assert!(gate.resnapshot_required());
    let seqs = drained(&mut gate);
    assert_eq!(seqs.len(), EVENT_QUEUE_LIMIT);
    assert_eq!((seqs[0], seqs[seqs.len() - 1]), (2, limit + 1));
}

#[test]
fn a_restart_keeps_nothing_of_the_previous_stream() {
    let mut gate = EventGate::new();
    gate.ingest(with(
        1,
        EventEffect::Frame {
            window: 1,
            frame: Some(rect(1)),
        },
    ))
    .expect("in order");
    assert!(gate.ingest(event(5)).is_err());

    gate.restart(false);
    assert!(!gate.resnapshot_required());
    assert_eq!(gate.frame(1), None);
    assert!(gate.drain().is_empty());
    assert_eq!(gate.ingest(event(1)), Ok(Intake::Queued));

    gate.restart(true);
    assert!(gate.resnapshot_required());
}

#[test]
fn draining_the_backlog_keeps_the_expectation_and_the_frames() {
    let mut gate = EventGate::new();
    gate.ingest(event(1)).expect("in order");
    gate.set_frame(9, rect(9));
    assert_eq!(drained(&mut gate), [1]);
    assert!(gate.drain().is_empty());
    assert_eq!(gate.frame(9), Some(rect(9)));
    assert_eq!(gate.ingest(event(2)), Ok(Intake::Queued));
}

#[test]
fn a_snapshot_replaces_the_known_frames_and_lifts_the_demand() {
    let mut gate: EventGate<Event> = EventGate::default();
    gate.set_frame(1, rect(1));
    gate.require_resnapshot();
    assert!(gate.resnapshot_required());

    gate.clear_resnapshot();
    gate.replace_frames([(2, rect(2))]);
    assert!(!gate.resnapshot_required());
    assert_eq!((gate.frame(1), gate.frame(2)), (None, Some(rect(2))));
}
