// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_backend::events::BackendEvent;
use tessera_backend::events::retention::StaleWatch;
use tessera_backend::facets::{WindowInfo, WindowState};
use tessera_backend::inventory_events;
use tessera_core::geometry::Rect;
use tessera_core::observed::{Observed, WindowMembership};
use tessera_core::ops::STALE_HOLD_LIMIT;

#[test]
fn failed_reads_keep_last_frame_until_exact_disappearance_event() {
    let id = id(7);
    let frame = Rect::new(42, 20, 300, 200).expect("frame");
    let state = WindowState {
        iconic: Observed::Known(false),
        fullscreen: Observed::Known(false),
        maximized: Observed::Known(false),
        modal: Observed::Known(false),
        sticky: Observed::Known(false),
        off_space: Observed::Known(false),
        fixed_size: Observed::Known(false),
    };
    let window = WindowInfo {
        window: id,
        frame,
        client: frame,
        extents: None,
        state,
        membership: WindowMembership::All,
        output: None,
    };
    let previous = HashMap::from([(id, window.clone())]);
    let mut last = LastKnown::default();
    assert_eq!(
        last.settle(id, Ok::<_, ErrKind>(window.clone()), classify, || false),
        Settled::Fresh(window)
    );
    let now = Instant::now();
    let mut watch = StaleWatch::default();
    for failure in [ErrKind::Transient, ErrKind::Other] {
        let Settled::Stale(replayed) = last.settle(id, Err(failure), classify, || false) else {
            panic!("expected replay")
        };
        assert_eq!(replayed.frame, frame);
        assert!(inventory_events(&previous, &[replayed]).is_empty());
        assert_eq!(watch.held(last.stale(), now), HashSet::from([id]));
    }
    assert!(watch.held(last.stale(), now + STALE_HOLD_LIMIT).is_empty());
    assert_eq!(watch.released(), vec![id]);
    assert_eq!(
        last.settle(id, Err(ErrKind::Gone), classify, || panic!(
            "gone must not probe"
        )),
        Settled::Gone
    );
    assert_eq!(
        inventory_events(&previous, &[]),
        vec![BackendEvent::WindowDisappeared(id)]
    );
    assert!(watch.held(last.stale(), now + STALE_HOLD_LIMIT).is_empty());
    assert!(watch.released().is_empty());
}
