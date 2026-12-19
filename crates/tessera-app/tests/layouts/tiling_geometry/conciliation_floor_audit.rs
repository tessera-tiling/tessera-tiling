// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout conciliator: the floors a clamp teaches.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_backend::{BackendEvent, GeometryOutcome, GeometryStatus, WindowId};

/// A window the window manager places narrower than its learned floor proves
/// the floor wrong (a transient frame, an earlier displacement): an `Applied`
/// answer lowers the floor, so it never keeps distorting, or freezing, every
/// later layout.
#[test]
fn an_applied_frame_narrower_than_the_floor_lowers_it() {
    let mut fx = fixture(CONFIG);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(clamped(1, rect(0, 0, 500, 800), rect(0, 0, 520, 800)));
    fx.tick();
    assert_eq!(
        fx.session
            .state()
            .learned_minimum(WindowId::new(1))
            .map(|minimum| minimum.width),
        Some(520),
        "precondition: the clamp teaches 520 px"
    );
    // Later the window manager applies a 480 px frame: the window accepts it.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            WindowId::new(1),
            rect(0, 0, 480, 800),
            rect(0, 0, 480, 800),
            GeometryStatus::Applied,
        )));
    fx.tick();

    let learned = fx.session.state().learned_minimum(WindowId::new(1));
    assert!(
        learned.is_none_or(|minimum| minimum.width <= 480),
        "window 1 accepted 480 px, yet its floor stays {learned:?}"
    );
}

/// Floors are keyed by window id and removed when the window closes. A reused
/// X11 id starts without the previous client's floor.
#[test]
fn a_closed_window_forgets_its_floor() {
    let mut fx = fixture(CONFIG);
    fx.push_event(clamped(2, rect(500, 0, 500, 800), rect(480, 0, 520, 800)));
    fx.tick();
    assert!(
        fx.session
            .state()
            .learned_minimum(WindowId::new(2))
            .is_some(),
        "precondition: the clamp teaches a floor"
    );
    let mut inventory = snapshot();
    inventory.windows.retain(|window| window.window.raw() != 2);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(WindowId::new(2)));
    fx.tick();

    assert!(
        fx.session.state().window(WindowId::new(2)).is_none(),
        "precondition: window 2 is gone"
    );
    assert_eq!(
        fx.session.state().learned_minimum(WindowId::new(2)),
        None,
        "window 2 closed but keeps its floor"
    );
}
