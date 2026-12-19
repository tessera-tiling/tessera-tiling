// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Inventory sources: the active xfconf provider and snapshot reconciliation by identity.

use tessera_backend::WindowId;
use tessera_core::geometry::Rect;

use crate::common;

#[test]
fn xfconf_inventory_uses_active_provider_not_default_or_child_properties() {
    use tessera_backend_x11::xfwm4::keyboard::parse_xfconf_inventory;
    let rows = "/commands/custom/override true\n/commands/custom/<Primary><Alt>t exo-open --launch TerminalEmulator\n/commands/custom/<Primary><Alt>t/startup-notify true\n/commands/default/<Alt>F1 unused\n/xfwm4/default/<Alt>F4 close_window_key\n";
    let occupied = parse_xfconf_inventory(rows);
    assert_eq!(occupied.len(), 1);
    assert!(
        !occupied
            .iter()
            .any(|entry| entry.command == "close_window_key")
    );
    assert!(!occupied.iter().any(|entry| entry.command == "unused"));
}

#[test]
fn snapshot_reconciliation_by_identity_recovers_state_without_duplicating_lifecycle() {
    use std::collections::HashMap;
    use tessera_backend::{BackendEvent, WindowInfo, WindowState};
    use tessera_backend_x11::inventory_events;
    use tessera_core::WorkspaceId;

    let r1 = Rect::new(0, 0, 800, 600).unwrap();
    let r2 = Rect::new(100, 100, 640, 480).unwrap();
    let r2_moved = Rect::new(150, 120, 640, 480).unwrap();
    let r3 = Rect::new(200, 200, 400, 300).unwrap();

    let win = |id: u64, rect: Rect, state: WindowState, ws: u32| WindowInfo {
        state,
        membership: WorkspaceId::new(ws).into(),
        ..common::window_info(WindowId::new(id), rect)
    };

    let w1 = win(1, r1, tessera_backend_test_support::ordinary(), 0);
    let w2 = win(2, r2, tessera_backend_test_support::ordinary(), 0);
    let w3 = win(3, r3, tessera_backend_test_support::ordinary(), 0);

    // Initial snapshot contains windows 1 and 2.
    let mut initial_snapshot = HashMap::new();
    initial_snapshot.insert(w1.window, w1.clone());
    initial_snapshot.insert(w2.window, w2.clone());

    // Second snapshot obtained after non-atomic event stream:
    // - window 1 remains unchanged: identity match must NOT emit duplicate lifecycle
    // - window 2 moved and changed state: identity match emits frame and state changes, but NOT appeared/disappeared
    // - window 3 is newly discovered: emits WindowAppeared
    let mut w2_updated = w2.clone();
    w2_updated.frame = r2_moved;
    w2_updated.state.fullscreen = tessera_core::observed::Observed::Known(true);

    let second_snapshot = vec![w1.clone(), w2_updated.clone(), w3.clone()];
    let events = inventory_events(&initial_snapshot, &second_snapshot);

    assert_eq!(
        events,
        vec![
            BackendEvent::WindowFrameChanged {
                window: WindowId::new(2),
                frame: r2_moved,
            },
            BackendEvent::WindowStateChanged {
                window: WindowId::new(2),
                state: w2_updated.state,
            },
            BackendEvent::WindowAppeared(WindowId::new(3)),
        ],
        "non-atomic second snapshot reconciles by identity without duplicate lifecycle"
    );

    // Third snapshot where window 1 is withdrawn:
    // WindowDisappeared emitted for window 1, no duplicate events for windows 2 and 3.
    let mut current_observed = HashMap::new();
    current_observed.insert(w1.window, w1.clone());
    current_observed.insert(w2_updated.window, w2_updated.clone());
    current_observed.insert(w3.window, w3.clone());

    let third_snapshot = vec![w2_updated.clone(), w3.clone()];
    let events3 = inventory_events(&current_observed, &third_snapshot);
    assert_eq!(
        events3,
        vec![BackendEvent::WindowDisappeared(WindowId::new(1))],
        "withdrawn window emits single disappearance without lifecycle duplicates for survivors"
    );
}
