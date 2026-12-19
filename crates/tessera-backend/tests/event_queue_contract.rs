// SPDX-License-Identifier: GPL-3.0-or-later
//! One queue for every adapter: past the limit one queued event gives way, as its policy says,
//! and the loss is reported exactly once, as the `Lost` slot that leads the next drain.

use tessera_backend::{EVENT_QUEUE_LIMIT, EventQueue, Eviction, Slot};

/// An event the policy of [`owed_last`] never gives up while anything else can go.
const OWED: usize = usize::MAX;

/// The oldest event makes room.
fn oldest_goes() -> EventQueue<usize> {
    EventQueue::new(|_, _| Eviction::First)
}

/// `OWED` outlives every other event.
fn owed_last() -> EventQueue<usize> {
    EventQueue::new(|queued, _| {
        if *queued == OWED {
            Eviction::LastResort
        } else {
            Eviction::First
        }
    })
}

fn drain<E>(queue: &mut EventQueue<E>) -> Vec<Slot<E>> {
    queue.drain().collect()
}

#[test]
fn overflow_drops_the_oldest_event_and_leads_the_drain_with_the_loss() {
    let mut queue = oldest_goes();
    for id in 0..EVENT_QUEUE_LIMIT + 3 {
        queue.push(id);
    }
    let slots = drain(&mut queue);
    assert_eq!(slots.first(), Some(&Slot::Lost { dropped: 3 }));
    assert_eq!(slots.len(), EVENT_QUEUE_LIMIT + 1);
    assert_eq!(slots.get(1), Some(&Slot::Event(3)), "the three oldest went");
    assert_eq!(slots.last(), Some(&Slot::Event(EVENT_QUEUE_LIMIT + 2)));
    assert!(drain(&mut queue).is_empty(), "the loss is reported once");
}

#[test]
fn exactly_the_limit_loses_nothing() {
    let mut queue = oldest_goes();
    for id in 0..EVENT_QUEUE_LIMIT {
        assert!(!queue.push(id), "nothing gave way for event {id}");
    }
    assert!(!queue.overflowed());
    let slots = drain(&mut queue);
    assert_eq!(slots.len(), EVENT_QUEUE_LIMIT);
    assert!(slots.iter().all(|slot| matches!(slot, Slot::Event(_))));
}

#[test]
fn an_owed_event_outlives_older_ones() {
    let mut queue = owed_last();
    queue.push(OWED);
    for id in 0..EVENT_QUEUE_LIMIT {
        queue.push(id);
    }
    let slots = drain(&mut queue);
    assert_eq!(slots.first(), Some(&Slot::Lost { dropped: 1 }));
    assert_eq!(slots.get(1), Some(&Slot::Event(OWED)));
    assert_eq!(
        slots.get(2),
        Some(&Slot::Event(1)),
        "the oldest event that was not owed went"
    );
    assert_eq!(slots.len(), EVENT_QUEUE_LIMIT + 1);
}

#[test]
fn a_backlog_of_nothing_but_owed_events_loses_its_oldest() {
    let mut queue = EventQueue::new(|_, _| Eviction::LastResort);
    for id in 0..EVENT_QUEUE_LIMIT + 1 {
        queue.push(id);
    }
    let slots = drain(&mut queue);
    assert_eq!(slots.first(), Some(&Slot::Lost { dropped: 1 }));
    assert_eq!(slots.get(1), Some(&Slot::Event(1)));
    assert_eq!(slots.len(), EVENT_QUEUE_LIMIT + 1);
}

#[test]
fn an_event_that_never_gives_way_grows_the_backlog_and_still_reports_the_overflow() {
    let mut queue = EventQueue::new(|_, _| Eviction::Never);
    for id in 0..EVENT_QUEUE_LIMIT + 2 {
        assert_eq!(queue.push(id), id >= EVENT_QUEUE_LIMIT, "event {id}");
    }
    assert_eq!(queue.len(), EVENT_QUEUE_LIMIT + 2);
    let slots = drain(&mut queue);
    assert_eq!(slots.first(), Some(&Slot::Lost { dropped: 2 }));
    assert_eq!(slots.get(1), Some(&Slot::Event(0)), "nothing gave way");
    assert_eq!(slots.len(), EVENT_QUEUE_LIMIT + 3);
}

#[test]
fn the_arriving_event_picks_which_queued_event_gives_way() {
    // (window, sequence): a newer event of a window replaces the older one of that window.
    let mut queue = EventQueue::new(|queued: &(usize, usize), incoming: &(usize, usize)| {
        if queued.0 == incoming.0 {
            Eviction::First
        } else {
            Eviction::Never
        }
    });
    for window in 0..EVENT_QUEUE_LIMIT {
        queue.push((window, 0));
    }
    queue.push((7, 1));
    queue.push((EVENT_QUEUE_LIMIT, 1)); // no window to replace: the backlog grows
    let slots = drain(&mut queue);
    assert_eq!(slots.first(), Some(&Slot::Lost { dropped: 2 }));
    assert!(
        !slots.contains(&Slot::Event((7, 0))),
        "the older event gave way"
    );
    assert!(slots.contains(&Slot::Event((7, 1))));
    assert!(slots.contains(&Slot::Event((EVENT_QUEUE_LIMIT, 1))));
    assert_eq!(slots.len(), EVENT_QUEUE_LIMIT + 2);
}

#[test]
fn losses_inside_and_outside_the_backlog_merge_into_one_slot() {
    let mut queue = oldest_goes();
    for id in 0..EVENT_QUEUE_LIMIT + 1 {
        queue.push(id);
    }
    queue.mark_lost();
    assert!(queue.overflowed());
    assert_eq!(
        drain(&mut queue).first(),
        Some(&Slot::Lost { dropped: 2 }),
        "one eviction and one loss outside the backlog"
    );
}

#[test]
fn clearing_forgets_the_backlog_and_the_loss_it_carried() {
    let mut queue = oldest_goes();
    for id in 0..EVENT_QUEUE_LIMIT + 1 {
        queue.push(id);
    }
    queue.clear();
    assert!(queue.is_empty() && !queue.overflowed());
    assert!(drain(&mut queue).is_empty());
}
