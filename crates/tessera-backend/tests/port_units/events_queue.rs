// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::events::queue::*;
use tessera_backend::events::{BackendEvent, SessionInvalidation};
use tessera_core::geometry::Rect;
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::WindowId;

fn frame(window: u64) -> BackendEvent {
    BackendEvent::WindowFrameChanged {
        window: WindowId::new(window),
        frame: Rect::new(0, 0, 10, 10).expect("valid frame"),
    }
}

fn queue() -> EventQueue<BackendEvent> {
    EventQueue::new(BackendEvent::eviction)
}

/// What a session hands the application: a loss leads as an invalidation.
fn drain(queue: &mut EventQueue<BackendEvent>) -> Vec<BackendEvent> {
    BackendEvent::from_drained(SessionEpoch::initial(), queue.drain())
}

#[test]
fn an_opposite_window_transition_cancels_the_pending_removal() {
    use std::time::{Duration, Instant};
    use tessera_backend::events::lifecycle::{LifecycleTransition, WindowLifecycle};

    let now = Instant::now();
    let delay = Duration::from_millis(30);
    let id = WindowId::new(7);
    let mut lifecycle = WindowLifecycle::new(delay);
    lifecycle.on_map(id, now);
    assert!(
        lifecycle
            .poll(now + delay - Duration::from_millis(1))
            .is_empty()
    );
    assert_eq!(
        lifecycle.poll(now + delay),
        [LifecycleTransition::Mapped(id)]
    );
    lifecycle.on_unmap(id, now + delay);
    lifecycle.on_map(id, now + delay + Duration::from_millis(1));
    assert!(lifecycle.poll(now + delay * 2).is_empty());
    assert_eq!(
        lifecycle.on_destroy(id),
        Some(LifecycleTransition::Destroyed(id))
    );
}

#[test]
fn a_queue_without_events_drains_nothing() {
    let mut queue = queue();
    assert!(queue.is_empty());
    assert!(drain(&mut queue).is_empty());
}

#[test]
fn events_are_drained_in_the_order_they_arrived() {
    let mut queue = queue();
    queue.push(BackendEvent::WindowAppeared(WindowId::new(1)));
    queue.push(BackendEvent::WindowDisappeared(WindowId::new(1)));
    let drained = drain(&mut queue);
    assert_eq!(drained.len(), 2);
    assert_eq!(drained[0], BackendEvent::WindowAppeared(WindowId::new(1)));
    assert_eq!(
        drained[1],
        BackendEvent::WindowDisappeared(WindowId::new(1))
    );
    assert!(queue.is_empty());
}

#[test]
fn a_full_queue_coalesces_repeated_keyboard_layout_changes() {
    let mut queue = queue();
    for _ in 0..EVENT_QUEUE_LIMIT {
        assert!(!queue.push(BackendEvent::KeyboardLayoutChanged));
    }
    // A layout change carries no payload: the queued one already says it all.
    assert!(queue.push(BackendEvent::KeyboardLayoutChanged));
    assert_eq!(queue.len(), EVENT_QUEUE_LIMIT);
    let drained = drain(&mut queue);
    assert_eq!(drained.first(), Some(&invalidated()));
    let layout_changes = drained
        .iter()
        .filter(|event| matches!(event, BackendEvent::KeyboardLayoutChanged))
        .count();
    assert_eq!(layout_changes, EVENT_QUEUE_LIMIT);
}

#[test]
fn a_critical_event_never_evicts_a_keyboard_layout_change() {
    let mut queue = queue();
    queue.push(BackendEvent::KeyboardLayoutChanged);
    for index in 0..EVENT_QUEUE_LIMIT - 1 {
        queue.push(frame(index as u64));
    }
    assert_eq!(queue.len(), EVENT_QUEUE_LIMIT);
    let destroyed = BackendEvent::WindowDisappeared(WindowId::new(7));
    assert!(queue.push(destroyed));
    let drained = drain(&mut queue);
    assert_eq!(drained.first(), Some(&invalidated()));
    let layout_changes = drained
        .iter()
        .filter(|event| matches!(event, BackendEvent::KeyboardLayoutChanged))
        .count();
    assert_eq!(layout_changes, 1);
    assert!(drained.contains(&destroyed));
}

#[test]
fn a_full_queue_of_critical_events_grows_instead_of_losing_one_and_reports_the_overflow() {
    let mut queue = queue();
    for index in 0..EVENT_QUEUE_LIMIT {
        queue.push(BackendEvent::WindowAppeared(WindowId::new(index as u64)));
    }
    let destroyed = BackendEvent::WindowDisappeared(WindowId::new(7));
    assert!(queue.push(destroyed));
    assert!(queue.push(frame(7)), "no queued frame to replace either");
    assert_eq!(queue.len(), EVENT_QUEUE_LIMIT + 2);
    let drained = drain(&mut queue);
    assert_eq!(drained.first(), Some(&invalidated()));
    assert_eq!(drained.len(), EVENT_QUEUE_LIMIT + 3);
    assert!(drained.contains(&destroyed));
}

#[test]
fn an_overflow_invalidates_the_session_before_anything_else() {
    let mut queue = queue();
    for index in 0..EVENT_QUEUE_LIMIT {
        queue.push(frame(index as u64));
    }
    queue.push(frame(0));
    let drained = drain(&mut queue);
    assert_eq!(drained.first(), Some(&invalidated()));
    assert!(!queue.overflowed());
}

#[test]
fn a_destroyed_window_is_never_coalesced_away() {
    let mut queue = queue();
    for index in 0..EVENT_QUEUE_LIMIT {
        queue.push(frame(index as u64));
    }
    let destroyed = BackendEvent::WindowDisappeared(WindowId::new(7));
    assert!(queue.push(destroyed));
    let drained = drain(&mut queue);
    assert!(drained.contains(&destroyed));
}

fn invalidated() -> BackendEvent {
    BackendEvent::SessionInvalidated {
        epoch: SessionEpoch::initial(),
        reason: SessionInvalidation::EventLoss,
    }
}

fn ready(sequence: u64) -> BackendEvent {
    BackendEvent::SnapshotReady {
        epoch: SessionEpoch::initial(),
        sequence,
    }
}

#[test]
fn nothing_is_owed_without_an_invalidation() {
    let tracker = ResyncTracker::default();
    tracker.snapshot_read();
    assert!(
        tracker
            .drained(SessionEpoch::initial(), Vec::new())
            .is_empty()
    );
}

#[test]
fn an_invalidation_is_settled_by_the_next_snapshot_once() {
    let tracker = ResyncTracker::default();
    let epoch = SessionEpoch::initial();
    assert_eq!(tracker.drained(epoch, vec![invalidated()]), [invalidated()]);
    // No snapshot has been read: nothing is released, however many drains pass.
    assert!(tracker.drained(epoch, Vec::new()).is_empty());

    tracker.snapshot_read();
    let later = BackendEvent::OutputsChanged;
    assert_eq!(tracker.drained(epoch, vec![later]), [ready(1), later]);
    assert!(tracker.drained(epoch, Vec::new()).is_empty());

    // The release was paid: a snapshot with nothing pending owes none.
    tracker.snapshot_read();
    assert!(tracker.drained(epoch, Vec::new()).is_empty());
}

#[test]
fn an_invalidation_that_follows_the_release_is_owed_its_own() {
    let tracker = ResyncTracker::default();
    let epoch = SessionEpoch::initial();
    assert_eq!(tracker.drained(epoch, vec![invalidated()]), [invalidated()]);
    tracker.snapshot_read();
    // The application is released and suspended again, in that order.
    assert_eq!(
        tracker.drained(epoch, vec![invalidated()]),
        [ready(1), invalidated()]
    );
    tracker.snapshot_read();
    assert_eq!(tracker.drained(epoch, Vec::new()), [ready(2)]);
}
#[test]
fn neutral_event_kinds_control_coalescing_and_flood_protection() {
    use tessera_backend::events::BackendEventKind;

    assert!(BackendEventKind::WindowMovement.coalesces());
    assert!(BackendEventKind::WindowRename.coalesces());
    assert!(!BackendEventKind::Other.coalesces());
    assert!(BackendEventKind::PickCompletion.survives_flood());
    assert!(BackendEventKind::Shortcut.survives_flood());
    assert!(BackendEventKind::ShellRestart.survives_flood());
    assert!(!BackendEventKind::Other.survives_flood());
}

#[test]
fn an_open_window_is_kept_only_when_unaccounted_and_its_rectangle_is_readable() {
    use tessera_backend::events::retention::should_keep_open_window;

    assert!(should_keep_open_window(false, true));
    assert!(!should_keep_open_window(true, true));
    assert!(!should_keep_open_window(false, false));
}
