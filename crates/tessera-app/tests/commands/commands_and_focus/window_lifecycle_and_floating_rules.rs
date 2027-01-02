// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests proving:
//! - `WindowAppeared` and `WindowDisappeared` transitions add/remove windows cleanly from the
//!   active workspace tile tree and redistribute remaining tiled windows to cover the `WorkArea`;
//! - Dialogs, transient windows, and fixed-size utility windows float automatically without
//!   mutating user floating rules in `Config`;
//! - Fullscreen and minimized transitions temporarily exclude the window from tiling geometry
//!   requests and restore its tiled slot when unminimized/exiting fullscreen.

#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::*;

use tessera_backend::{BackendEvent, WindowId};

const CONFIG: &str = "layouts:\n  - tall\n  - wide\n";

#[test]
fn window_appeared_adds_to_tile_tree_and_redistributes_geometry() {
    let mut inventory = snapshot();
    let initial_count = inventory.windows.len();
    let mut fx = fixture_with(CONFIG, Some(inventory.clone()));

    // Settle initial tiling.
    let _initial_log = fx.tick();
    let initial_placements = fx
        .session
        .state()
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    let initial_placement_count = initial_placements.len();
    assert_eq!(
        initial_placement_count, 2,
        "windows 1 and 2 are tiled on output 0: {initial_placements:?}"
    );

    // Add a new tiled window via WindowAppeared event (large enough to not auto-float).
    fx.shared.take();
    let new_window = window(100, SCREEN_A, rect(250, 0, 750, 800));
    inventory.windows.push(new_window);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(100)));

    let added_log = fx.tick();

    // Verify that window count increased.
    let state = fx.session.state();
    assert_eq!(
        state.managed_window_count(),
        initial_count + 1,
        "added window increases managed count"
    );

    // Verify placements exist (redistribution occurred).
    let placements = state
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    assert_eq!(
        placements.len(),
        initial_placement_count + 1,
        "the new window gets one placement: {placements:?}"
    );
    assert!(
        placements.iter().any(|p| p.window == WindowId::new(100)),
        "the new window is placed: {placements:?}"
    );
    assert!(
        added_log
            .iter()
            .any(|line| line.starts_with("geometry:100:")),
        "the new window gets a geometry request: {added_log:?}"
    );
}

#[test]
fn window_disappeared_removes_from_tile_tree_and_redistributes_geometry() {
    let inventory = snapshot();
    let initial_window_count = inventory.windows.len();
    let mut fx = fixture_with(CONFIG, Some(inventory));

    // Settle initial tiling.
    let _initial_log = fx.tick();
    let initial_placements = fx
        .session
        .state()
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    let initial_placement_count = initial_placements.len();
    assert_eq!(
        initial_placement_count, 2,
        "windows 1 and 2 are tiled on output 0: {initial_placements:?}"
    );

    // Remove the first tiled window via WindowDisappeared event.
    let removed_window = initial_placements[0].window;
    fx.shared.take();
    let mut reduced_inventory = snapshot();
    reduced_inventory
        .windows
        .retain(|w| w.window != removed_window);
    *fx.shared.inventory.lock().unwrap() = Some(reduced_inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(removed_window));

    let _removed_log = fx.tick();

    let state = fx.session.state();
    assert!(
        state.window(removed_window).is_none(),
        "removed window is no longer in state"
    );
    assert_eq!(
        state.managed_window_count(),
        initial_window_count - 1,
        "one fewer window in state"
    );

    // Verify remaining windows still have placements.
    let placements = state
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    assert_eq!(
        placements.len(),
        initial_placement_count - 1,
        "placements redistributed after removal"
    );
}

/// A dialog, a transient window and a fixed-size utility window float because
/// of what they are, not because of a rule: the configuration file the user
/// owns is byte for byte what it was.
#[test]
fn floating_window_kinds_float_without_touching_the_config() {
    use tessera_backend::WindowState;
    use tessera_backend::facets::{WindowMetadata, WindowType};

    let fixed_size = WindowState {
        fixed_size: tessera_core::observed::Observed::Known(true),
        ..tessera_backend_test_support::ordinary()
    };
    let cases = [
        (
            "dialog",
            rect(200, 200, 400, 400),
            WindowMetadata {
                parent: tessera_core::observed::ParentRelation::Parent(WindowId::new(1)),
                window_types: vec![WindowType::Dialog],
                accepts_input: Some(true),
                ..app_metadata("dialog", "Dialog", "File Open")
            },
            BackendEvent::WindowMetadataChanged(WindowId::new(4)),
        ),
        (
            "transient",
            rect(100, 100, 300, 300),
            WindowMetadata {
                parent: tessera_core::observed::ParentRelation::Parent(WindowId::new(1)),
                accepts_input: Some(true),
                ..app_metadata("child", "Child", "Child Window")
            },
            BackendEvent::WindowMetadataChanged(WindowId::new(4)),
        ),
        (
            "fixed-size utility",
            rect(50, 50, 200, 150),
            WindowMetadata {
                window_types: vec![WindowType::Utility],
                accepts_input: Some(true),
                ..app_metadata("util", "Utility", "Tool")
            },
            BackendEvent::WindowStateChanged {
                window: WindowId::new(4),
                state: fixed_size,
            },
        ),
    ];

    for (kind, frame, metadata, event) in cases {
        let mut fx = fixture(CONFIG);
        fx.shared.take();
        let config_before = std::fs::read(&fx.config).unwrap();

        let mut inventory = snapshot();
        inventory.windows.push(window(4, SCREEN_A, frame));
        *fx.shared.inventory.lock().unwrap() = Some(inventory);
        fx.shared
            .metadata
            .lock()
            .unwrap()
            .insert(WindowId::new(4), metadata);
        fx.push_event(event);
        fx.tick();

        let state = fx.session.state();
        let floating = state
            .window(WindowId::new(4))
            .unwrap_or_else(|| panic!("{kind} window exists in state"));
        assert!(floating.is_floating(), "{kind} floats: {floating:?}");
        assert!(
            !floating.placement().is_tiled(),
            "{kind} does not participate in tiling"
        );
        assert_eq!(
            std::fs::read(&fx.config).unwrap(),
            config_before,
            "{kind} floats by its type, so the config file is untouched"
        );
    }
}

#[test]
fn fullscreen_window_excludes_from_tiling_and_restores_on_exit() {
    let mut inventory = snapshot();
    inventory.windows.truncate(2);
    let mut fx = fixture_with(CONFIG, Some(inventory));

    // Capture work area before any borrows.
    let work_area_copy = *fx
        .session
        .state()
        .work_areas()
        .get(&tessera_core::model::OutputId::new(0))
        .unwrap();

    // Verify initial tiling: windows 1 and 2 split the work area.
    let initial_placements = fx
        .session
        .state()
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    assert_eq!(initial_placements.len(), 2);

    fx.shared.take();

    // Window 1 enters fullscreen.
    let mut fs_inventory = snapshot();
    fs_inventory.windows.truncate(2);
    fs_inventory.windows[0].state.fullscreen = tessera_core::observed::Observed::Known(true);
    fs_inventory.windows[0].frame = work_area_copy;
    fs_inventory.windows[0].client = work_area_copy;
    *fx.shared.inventory.lock().unwrap() = Some(fs_inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowStateChanged {
            window: WindowId::new(1),
            state: tessera_backend::WindowState {
                fullscreen: tessera_core::observed::Observed::Known(true),
                ..tessera_backend_test_support::ordinary()
            },
        });

    let _fs_log = fx.tick();

    let state = fx.session.state();
    let w1 = state.window(WindowId::new(1)).expect("window 1 exists");
    assert_eq!(
        w1.observed.fullscreen,
        tessera_core::observed::Observed::Known(true),
        "window 1 is fullscreen"
    );

    // In fullscreen, window 1 does not participate in tiling geometry.
    let fs_placements = state
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    assert_eq!(
        fs_placements.len(),
        1,
        "only one window tiled while the other is fullscreen: {fs_placements:?}"
    );
    assert_eq!(
        fs_placements[0].window,
        WindowId::new(2),
        "window 2 alone is tiled"
    );

    // Window 2 expands to cover the work area while window 1 is fullscreen.
    assert_eq!(
        fs_placements[0].frame, work_area_copy,
        "remaining window covers work area"
    );

    fx.shared.take();

    // Window 1 exits fullscreen.
    let mut restored_inventory = snapshot();
    restored_inventory.windows.truncate(2);
    restored_inventory.windows[0].state.fullscreen = tessera_core::observed::Observed::Known(false);
    restored_inventory.windows[0].frame = rect(0, 0, 500, 800);
    restored_inventory.windows[0].client = rect(0, 0, 500, 800);
    *fx.shared.inventory.lock().unwrap() = Some(restored_inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowStateChanged {
            window: WindowId::new(1),
            state: tessera_backend_test_support::ordinary(),
        });

    let _restored_log = fx.tick();

    let state = fx.session.state();
    let w1_after = state.window(WindowId::new(1)).expect("window 1 exists");
    assert_eq!(
        w1_after.observed.fullscreen,
        tessera_core::observed::Observed::Known(false),
        "window 1 exited fullscreen"
    );

    // Tiling is restored: both windows tile again, splitting the work area.
    let restored_placements = state
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    assert_eq!(
        restored_placements.len(),
        2,
        "both windows tile after fullscreen exit: {restored_placements:?}"
    );
    assert!(
        restored_placements
            .iter()
            .any(|p| p.window == WindowId::new(1)),
        "window 1 has a tiling placement"
    );
    assert!(
        restored_placements
            .iter()
            .any(|p| p.window == WindowId::new(2)),
        "window 2 has a tiling placement"
    );
}

#[test]
fn minimized_window_excludes_from_tiling_and_restores_on_unminimize() {
    let mut inventory = snapshot();
    inventory.windows.truncate(2);
    let mut fx = fixture_with(CONFIG, Some(inventory));

    // Capture work area before any borrows.
    let work_area_copy = *fx
        .session
        .state()
        .work_areas()
        .get(&tessera_core::model::OutputId::new(0))
        .unwrap();

    let initial_placements = fx
        .session
        .state()
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    assert_eq!(initial_placements.len(), 2);

    fx.shared.take();

    // Minimize window 2.
    let mut minimized_inventory = snapshot();
    minimized_inventory.windows.truncate(2);
    minimized_inventory.windows[1].state.iconic = tessera_core::observed::Observed::Known(true);
    *fx.shared.inventory.lock().unwrap() = Some(minimized_inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowStateChanged {
            window: WindowId::new(2),
            state: tessera_backend::WindowState {
                iconic: tessera_core::observed::Observed::Known(true),
                ..tessera_backend_test_support::ordinary()
            },
        });

    let _minimized_log = fx.tick();

    let state = fx.session.state();
    let w2 = state.window(WindowId::new(2)).expect("window 2 exists");
    assert_eq!(
        w2.observed.minimized,
        tessera_core::observed::Observed::Known(true),
        "window 2 is minimized"
    );

    // Only window 1 tiles; window 2 is excluded from tiling geometry.
    let minimized_placements = state
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    assert_eq!(
        minimized_placements.len(),
        1,
        "one window tiled while other is minimized"
    );
    assert_eq!(
        minimized_placements[0].window,
        WindowId::new(1),
        "window 1 tiles alone"
    );
    assert_eq!(
        minimized_placements[0].frame, work_area_copy,
        "window 1 covers full work area"
    );

    fx.shared.take();

    // Restore window 2.
    let mut restored_inventory = snapshot();
    restored_inventory.windows.truncate(2);
    restored_inventory.windows[1].state.iconic = tessera_core::observed::Observed::Known(false);
    restored_inventory.windows[1].frame = rect(100, 0, 400, 800);
    restored_inventory.windows[1].client = rect(100, 0, 400, 800);
    *fx.shared.inventory.lock().unwrap() = Some(restored_inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowStateChanged {
            window: WindowId::new(2),
            state: tessera_backend_test_support::ordinary(),
        });

    let restored_log = fx.tick();
    let state = fx.session.state();
    let restored_placements = state
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    let window_two = restored_placements
        .iter()
        .find(|placement| placement.window == WindowId::new(2))
        .expect("window 2 has a placement")
        .frame;
    let expected_geometry = format!(
        "geometry:2:{},{},{}x{}",
        window_two.x(),
        window_two.y(),
        window_two.width(),
        window_two.height()
    );
    assert!(
        restored_log
            .iter()
            .any(|command| command == &expected_geometry),
        "unminimize re-tiles window 2 on the backend: {restored_log:?}"
    );

    let w2_after = state.window(WindowId::new(2)).expect("window 2 exists");
    assert_eq!(
        w2_after.observed.minimized,
        tessera_core::observed::Observed::Known(false),
        "window 2 is no longer minimized"
    );

    // Both windows tile again.
    assert_eq!(
        restored_placements.len(),
        2,
        "both windows tile after unminimize"
    );

    assert_eq!(
        restored_placements[0].window,
        WindowId::new(1),
        "window 1 is tiled first"
    );
    assert_eq!(
        restored_placements[1].window,
        WindowId::new(2),
        "window 2 is tiled second"
    );
}

/// The configuration of the live macOS tests leaves every window of the user alone.
#[test]
fn a_live_test_session_moves_only_its_named_window_of_a_shared_application() {
    for (own_title, foreign_title) in [
        ("tessera-test-42-pane-a", "tessera-test-42-pane-a-foreign"),
        ("tessera-test-42-pane.a", "tessera-test-42-paneXa"),
    ] {
        let fixture_id = "com.apple.osascript";
        let config =
            tessera_backend_test_support::own_windows::tiles_only_titles(fixture_id, &[own_title]);
        let mut fx = fixture_off_plan(&config);
        fx.shared.metadata.lock().unwrap().insert(
            tessera_backend::WindowId::new(1),
            app_metadata(fixture_id, fixture_id, own_title),
        );
        fx.shared.metadata.lock().unwrap().insert(
            tessera_backend::WindowId::new(2),
            app_metadata(fixture_id, fixture_id, foreign_title),
        );
        for _ in 0..3 {
            fx.session.handle(Input::Tick).result.unwrap();
        }
        let moved: Vec<String> = fx
            .shared
            .take()
            .into_iter()
            .filter(|line| line.starts_with("geometry:"))
            .collect();
        assert!(!moved.is_empty(), "the window of the test is tiled");
        assert!(
            moved.iter().all(|line| line.starts_with("geometry:1:")),
            "{moved:?}"
        );
    }
}
