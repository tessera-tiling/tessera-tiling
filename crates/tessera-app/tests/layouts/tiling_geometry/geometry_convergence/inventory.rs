// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// A client that maps small and then grows by itself (a splash screen) is
/// judged by its size while Tessera owns no frame for it: once it is big
/// enough it tiles, instead of keeping the verdict of its first sight.
#[test]
fn a_small_window_that_grows_by_itself_is_tiled() {
    let mut fx = fixture(CONFIG);
    window_four_appears(&mut fx, rect(20, 20, 300, 200));
    fx.tick();
    assert!(
        fx.session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .is_floating(),
        "a 300x200 window floats while it is small"
    );

    let grown = rect(20, 20, 900, 600);
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let info = inventory
            .get_or_insert_with(snapshot)
            .windows
            .iter_mut()
            .find(|info| info.window == WindowId::new(4))
            .expect("window 4 is in the inventory");
        info.frame = grown;
        info.client = grown;
    }
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowFrameChanged {
            window: WindowId::new(4),
            frame: grown,
        });
    fx.tick();
    assert!(
        !fx.session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .is_floating(),
        "the grown window is judged by its new size and tiles"
    );
}

/// A window Tessera tiled stays tiled when the backend takes it out of the
/// inventory and brings it back (a Windows desktop switch cloaks and
/// uncloaks the windows of the other desktop). It returns at the frame
/// Tessera left it at, under the threshold: that is not the size it has on
/// its own, which the session kept.
#[test]
fn a_tiled_window_that_leaves_the_inventory_and_returns_is_still_tiled() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    let tiled = window_four_appears(&mut fx, rect(20, 20, 600, 600));
    fx.tick();
    let tile = requested_frame(&fx, 4);
    assert!(!floating(&fx, 4), "a 600x600 window tiles");
    clock.advance(RetryPolicy::default().settle_timeout * 2);

    let mut away = tiled.clone();
    away.windows.retain(|info| info.window != WindowId::new(4));
    *fx.shared.inventory.lock().unwrap() = Some(away);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(WindowId::new(4)));
    fx.tick();
    assert!(
        fx.session.state().window(WindowId::new(4)).is_none(),
        "the inventory no longer shows the window"
    );
    clock.advance(RetryPolicy::default().settle_timeout * 2);

    let narrow = rect(tile.x(), tile.y(), tile.width() - 4, tile.height());
    let mut back = tiled;
    let info = back
        .windows
        .iter_mut()
        .find(|info| info.window == WindowId::new(4))
        .expect("window 4 is in the inventory");
    info.frame = narrow;
    info.client = narrow;
    *fx.shared.inventory.lock().unwrap() = Some(back);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    let log = fx.tick();
    assert!(
        !floating(&fx, 4),
        "the window returns at {narrow:?}, under the threshold, and tiles"
    );
    assert_eq!(count(&log, "geometry:4:"), 1, "{log:?}");
}

#[test]
fn a_floating_window_moved_by_the_user_is_never_corrected() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .map(drop)
        .unwrap();
    fx.shared.take();

    let mut inventory = snapshot();
    let mut sent = Vec::new();
    for frame in [rect(700, 300, 500, 400), rect(640, 260, 500, 400)] {
        inventory.windows[0].frame = frame;
        inventory.windows[0].client = frame;
        *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowFrameChanged {
                window: WindowId::new(1),
                frame,
            });
        sent.extend(fx.tick());
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        sent.extend(fx.tick());
        assert_eq!(divergence_of(&fx, 1), None);
    }
    assert_eq!(count(&sent, "geometry:1:"), 0, "{sent:?}");
}

/// A window only the inventory brings, with no `WindowAppeared`, is planned by
/// the central reconciler and converges: one request, then silence.
#[test]
fn a_window_that_only_the_inventory_brings_converges_through_the_reconciler() {
    let mut first = snapshot();
    first.windows.truncate(1);
    let mut fx = fixture_with("layouts:\n  - tall\n", Some(first.clone()));
    let clock = fx.manual_clock();
    for id in [1, 4] {
        fx.shared.metadata.lock().unwrap().insert(
            WindowId::new(id),
            tessera_backend::facets::WindowMetadata {
                minimum_size: None,
                ..Default::default()
            },
        );
    }
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WorkspaceChanged(BackendWorkspaceId::new(0)));
    fx.tick();
    fx.shared.take();

    let mut brought = first;
    brought
        .windows
        .push(window(4, SCREEN_A, rect(20, 20, 600, 600)));
    *fx.shared.inventory.lock().unwrap() = Some(brought);
    clock.advance(Duration::from_secs(1));
    let log = fx.tick();
    assert!(fx.session.state().window(WindowId::new(4)).is_some());
    let output = *fx.session.state().work_areas().keys().next().unwrap();
    assert!(
        fx.session
            .state()
            .placements_for_output(output)
            .unwrap()
            .iter()
            .any(|placement| placement.window == WindowId::new(4))
    );
    requested_frame(&fx, 4);
    assert_eq!(count(&log, "geometry:4:"), 1, "{log:?}");

    clock.advance(Duration::from_secs(1));
    let log = fx.tick();
    assert!(divergence_of(&fx, 4).is_none());
    assert_eq!(count(&log, "geometry:"), 0, "{log:?}");

    clock.advance(Duration::from_secs(1));
    let log = fx.tick();
    assert_eq!(count(&log, "geometry:"), 0, "{log:?}");
}

/// A window that only leaves the inventory (no `WindowDisappeared`) frees its
/// tile: the central reconciler plans the window left.
#[test]
fn a_window_that_only_the_inventory_takes_away_is_replanned_through_the_reconciler() {
    let mut fx = fixture_with("layouts:\n  - tall\n", Some(snapshot()));
    let clock = fx.manual_clock();
    for _ in 0..3 {
        clock.advance(Duration::from_secs(1));
        fx.tick();
    }
    let mut left = snapshot();
    left.windows.truncate(1);
    *fx.shared.inventory.lock().unwrap() = Some(left);
    clock.advance(Duration::from_secs(1));
    let log = fx.tick();
    assert!(fx.session.state().window(WindowId::new(2)).is_none());
    let output = *fx.session.state().work_areas().keys().next().unwrap();
    let placed = fx
        .session
        .state()
        .placements_for_output(output)
        .unwrap()
        .iter()
        .find(|placement| placement.window == WindowId::new(1))
        .unwrap()
        .frame;
    assert_eq!(placed, fx.session.state().work_areas()[&output]);
    assert_eq!(requested_frame(&fx, 1), placed);
    assert_eq!(count(&log, "geometry:1:"), 1, "{log:?}");

    clock.advance(Duration::from_secs(1));
    fx.tick();
    clock.advance(Duration::from_secs(1));
    let log = fx.tick();
    assert_eq!(count(&log, "geometry:"), 0, "{log:?}");
}

/// A command that changes what the workspace tiles already retiles; the next
/// observation of the same inventory finds the plan covering it and owes no
/// second relayout.
#[test]
fn a_command_that_changes_the_tiled_set_owes_no_second_relayout() {
    let mut fx = fixture(CONFIG);
    fx.tick();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetWindowFloating {
            window: WindowId::new(2),
            floating: true,
        },
    ))
    .map(drop)
    .unwrap();
    let ((), log) = capture_logs("debug", || {
        fx.tick();
    });
    assert!(!log.contains("relayout="), "{log}");
}

#[test]
fn a_window_the_inventory_alone_brings_into_the_main_pane_lets_swap_main_restore_the_old_main() {
    let config = "layouts:\n  - tall\n  - wide\nnew-windows-to-main: true\n";
    let mut fx = fixture_with(config, Some(snapshot()));
    fx.tick();
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(20, 20, 500, 800)));
    inventory.active_window = Some(WindowId::new(4));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.session.handle(Input::Tick).result.unwrap();
    let ids = [4, 1, 2].map(WindowId::new);
    let order = |fx: &Fixture| {
        let state = fx.session.state();
        state.area_members(state.workspace, state.ordered_outputs()[0])
    };
    assert_eq!(order(&fx), ids);
    fx.handle(tessera_app::wiring::Input::Command(Command::SwapMain))
        .map(drop)
        .unwrap();
    assert_eq!(order(&fx), [1, 4, 2].map(WindowId::new));
}

/// With tiling off no plan is committed, so a command that changes the tiled
/// set must still move the recorded set: the next observation finds nothing
/// to relayout and orders no frame.
#[test]
fn a_float_toggle_with_tiling_off_owes_no_relayout_on_the_next_tick() {
    let mut fx = fixture(CONFIG);
    fx.tick();
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleTiling))
        .map(drop)
        .unwrap();
    assert!(!fx.session.state().policy.tiling_enabled);
    fx.tick();
    fx.shared.take();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetWindowFloating {
            window: WindowId::new(2),
            floating: true,
        },
    ))
    .map(drop)
    .unwrap();
    let (log, trace) = capture_logs("debug", || fx.tick());
    assert!(!trace.contains("relayout="), "{trace}");
    assert_eq!(count(&log, "geometry:"), 0, "{log:?}");
}
