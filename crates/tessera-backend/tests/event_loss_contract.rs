// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::events::queue::{EVENT_QUEUE_LIMIT, EventQueue};
use tessera_backend::{BackendEvent, SessionInvalidation, WindowId};
use tessera_core::SessionEpoch;
use tessera_core::geometry::Rect;

#[test]
fn overflowed_backend_event_queue_leads_drain_with_event_loss() {
    let mut queue = EventQueue::new(BackendEvent::eviction);
    let frame = |width| Rect::new(0, 0, width, 600).expect("positive rectangle");
    assert_eq!(queue.len(), 0);
    assert!(!queue.overflowed());

    for i in 0..EVENT_QUEUE_LIMIT {
        assert!(!queue.push(BackendEvent::WindowFrameChanged {
            window: WindowId::new(1),
            frame: frame((i % 500) as u32 + 100),
        }));
    }
    assert_eq!(queue.len(), EVENT_QUEUE_LIMIT);
    assert!(!queue.overflowed());

    assert!(queue.push(BackendEvent::WindowFrameChanged {
        window: WindowId::new(1),
        frame: frame(800),
    }));
    assert!(queue.overflowed());

    let drained = BackendEvent::from_drained(SessionEpoch::initial(), queue.drain());
    assert!(!queue.overflowed());
    assert_eq!(
        drained.first(),
        Some(&BackendEvent::SessionInvalidated {
            epoch: SessionEpoch::initial(),
            reason: SessionInvalidation::EventLoss,
        })
    );
}
