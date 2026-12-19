// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for layout wiring.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_backend::{BackendEvent, WindowId};

/// BT: the session feeds the stateful BSP tree and a new window dwindles.
///
/// The core keeps one `BspTree` per workspace and output. A new window
/// always splits the last (newest) leaf, never the focused one, so the first windows
/// keep their frames when another one opens.
#[test]
fn audit_bt_bsp_inserts_a_new_window_at_the_last_leaf() {
    let mut fx = fixture("layouts:\n  - bsp\n");
    fx.tick();
    let output = fx
        .session
        .state()
        .window(WindowId::new(1))
        .unwrap()
        .output();
    let before = fx.session.state().placements_for_output(output).unwrap();
    let frame = |placements: &[tessera_core::layout::Placement], id: u64| {
        placements
            .iter()
            .find(|placement| placement.window == WindowId::new(id))
            .unwrap_or_else(|| panic!("window {id} must be placed: {placements:?}"))
            .frame
    };
    assert_eq!(before.len(), 2, "{before:?}");

    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        tessera_backend::facets::WindowMetadata {
            pid: None,
            own_process: tessera_core::observed::Observed::Known(false),
            title: "Thunar".into(),
            instance: "thunar".into(),
            class: "Thunar".into(),
            app_names: Vec::new(),
            parent: tessera_core::observed::ParentRelation::KnownNone,
            window_types: vec![],
            accepts_input: None,
            minimum_size: None,
            maximum_size: None,
        },
    );
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(13, 17, 700, 600)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    for _ in 0..5 {
        fx.tick();
    }
    let state = fx.session.state();
    let observed = state
        .window(WindowId::new(4))
        .expect("window 4 is observed");
    assert!(observed.placement().is_tiled(), "{observed:?}");
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
    let after = state.placements_for_output(output).unwrap();

    assert_eq!(
        frame(&after, 1),
        frame(&before, 1),
        "window 1 was focused, yet the new window moved it: {after:?}"
    );
    assert_eq!(
        frame(&after, 4).x(),
        frame(&before, 2).x(),
        "the new window must split the last window 2: {after:?} / {:?}",
        state.windows
    );
}
