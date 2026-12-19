// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(unused_imports)]
use tessera_backend::events::BackendEvent;
use tessera_backend::*;
use tessera_core::geometry::Rect;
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

#[test]
fn a_full_queue_coalesces_the_repeatable_events() {
    let mut queue = queue();
    for index in 0..EVENT_QUEUE_LIMIT {
        assert!(!queue.push(frame(index as u64)));
    }
    assert_eq!(queue.len(), EVENT_QUEUE_LIMIT);
    // The queue is full: a repeatable event for a window that already has
    // one replaces it instead of growing the backlog.
    assert!(queue.push(frame(0)));
    assert_eq!(queue.len(), EVENT_QUEUE_LIMIT);
}

#[test]
fn the_queue_reports_its_own_overflow() {
    let mut queue = queue();
    assert!(!queue.overflowed());
    for index in 0..EVENT_QUEUE_LIMIT {
        queue.push(frame(index as u64));
    }
    queue.push(frame(0));
    assert!(queue.overflowed());
}
