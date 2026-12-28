// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout conciliator: the floors a clamp teaches.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_backend::{BackendEvent, WindowId};

/// A fresh accepted size below an overflow floater's earlier minimum disproves the bound.
#[test]
fn a_floater_observed_narrower_than_its_floor_lowers_it() {
    let mut fx = fixture("layouts: [tall]\noverflow-policy: float\n");
    let id = WindowId::new(1);
    fx.confirm_width_floor(id, 520);
    assert!(fx.session.state().window(id).unwrap().waits_for_space());
    fx.shared.min_widths.lock().unwrap().remove(&id);
    let accepted = rect(0, 0, 380, 800);
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let window = &mut inventory.as_mut().unwrap().windows[0];
        window.frame = accepted;
        window.client = accepted;
    }
    fx.push_event(BackendEvent::WindowFrameChanged {
        window: id,
        frame: accepted,
    });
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
    fx.confirm_width_floor(WindowId::new(2), 520);
    assert!(
        fx.session
            .state()
            .learned_minimum(WindowId::new(2))
            .is_some(),
        "precondition: measurements bind the floor"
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
