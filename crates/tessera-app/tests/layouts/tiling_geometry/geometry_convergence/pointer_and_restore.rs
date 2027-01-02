// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_tiled_window_held_by_a_drag_is_not_corrected_until_the_drop() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    let tiled = fx
        .session
        .state()
        .window(WindowId::new(1))
        .unwrap()
        .observed
        .frame;
    assert_eq!(tiled, Some(rect(0, 0, 500, 800)));

    let dragged = rect(300, 200, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = dragged;
    inventory.windows[0].client = dragged;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    // The backend holds the window from the drag's first move to the drop.
    fx.shared.held.lock().unwrap().insert(WindowId::new(1));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDragged {
            window: WindowId::new(1),
            frame: dragged,
        });
    let (mut during, trace) = capture_logs("tessera_app=debug", || fx.tick());
    assert!(
        trace.contains("event=\"WindowDragged\""),
        "live drag reaches the app's debug trace: {trace}"
    );
    assert!(trace.contains("window=WindowId(1)"), "{trace}");
    assert!(
        trace.contains("frame=Rect { x: 300, y: 200, width: 500, height: 800 }"),
        "{trace}"
    );
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .observed
            .frame,
        Some(dragged),
        "live observation follows the drag without snapping back"
    );
    for _ in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        during.extend(fx.tick());
        assert_eq!(divergence_of(&fx, 1), None);
    }
    assert_eq!(count(&during, "geometry:1:"), 0, "{during:?}");

    // Released inside its own tile, over no other window: it stays tiled and
    // goes back to its frame.
    fx.shared.held.lock().unwrap().clear();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window: WindowId::new(1),
            target: DropTarget::Position { x: 100, y: 100 },
        });
    let after = fx.tick();
    assert!(
        after.iter().any(|line| line == "geometry:1:0,0,500x800"),
        "{after:?}"
    );
}

/// The window is grabbed while its frame order is still being checked, so the order is given up.
#[test]
fn a_dropped_window_returns_at_once_after_its_order_was_given_up() {
    let mut fx = fixture(CONFIG);
    fx.every_window_goes_back();
    let clock = fx.manual_clock();
    let window = WindowId::new(1);
    let grabbed = rect(12, 25, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = grabbed;
    inventory.windows[0].client = grabbed;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(BackendEvent::WindowFrameChanged {
        window,
        frame: grabbed,
    });
    let given_up = (0..10).any(|_| {
        fx.tick();
        clock.advance(RetryPolicy::default().settle_timeout);
        divergence_of(&fx, 1).is_some_and(|divergence| divergence.exhausted)
    });
    assert!(given_up, "{:?}", divergence_of(&fx, 1));

    fx.shared.held.lock().unwrap().insert(window);
    fx.push_event(BackendEvent::WindowDragged {
        window,
        frame: grabbed,
    });
    let during = fx.tick();
    assert_eq!(count(&during, "geometry:1:"), 0, "{during:?}");

    fx.shared.held.lock().unwrap().clear();
    fx.push_event(BackendEvent::WindowDropped {
        window,
        target: DropTarget::Position { x: 100, y: 100 },
    });
    let after = fx.tick();
    assert!(
        after.iter().any(|line| line == "geometry:1:0,0,500x800"),
        "{after:?}"
    );
}

#[test]
fn user_drag_does_not_restore_a_superseded_target() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\nmouse-swaps-windows: true\n");
    let clock = fx.manual_clock();
    let tiled1 = fx
        .session
        .state()
        .window(WindowId::new(1))
        .unwrap()
        .observed
        .frame;
    let tiled2 = fx
        .session
        .state()
        .window(WindowId::new(2))
        .unwrap()
        .observed
        .frame;
    assert_eq!(tiled1, Some(rect(0, 0, 500, 800)));
    assert_eq!(tiled2, Some(rect(500, 0, 500, 800)));

    // User drags window 1 over window 2 (candidate swap target).
    let dragged_over_2 = rect(550, 100, 500, 800);
    let mut inventory = snapshot();
    inventory.windows[0].frame = dragged_over_2;
    inventory.windows[0].client = dragged_over_2;
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared.held.lock().unwrap().insert(WindowId::new(1));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDragged {
            window: WindowId::new(1),
            frame: dragged_over_2,
        });
    let mut during = fx.tick();
    for _ in 0..2 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        during.extend(fx.tick());
    }
    assert_eq!(count(&during, "geometry:1:"), 0, "{during:?}");
    assert_eq!(count(&during, "geometry:2:"), 0, "{during:?}");
    assert_eq!(divergence_of(&fx, 2), None);

    // User continues dragging far away outside the grid and drops there.
    let dragged_far = rect(2500, 1000, 500, 800);
    inventory.windows[0].frame = dragged_far;
    inventory.windows[0].client = dragged_far;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDragged {
            window: WindowId::new(1),
            frame: dragged_far,
        });
    fx.tick();

    fx.shared.held.lock().unwrap().clear();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window: WindowId::new(1),
            target: DropTarget::Position { x: 2500, y: 1000 },
        });
    let mut after = fx.tick();
    for _ in 0..2 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        after.extend(fx.tick());
    }
    let state1 = fx.session.state().window(WindowId::new(1)).unwrap();
    // The drop outside the grid floats window 1 at the drop, and the swap
    // candidate the drag passed over earlier is never completed behind it.
    assert!(state1.is_floating(), "dropped outside the grid: {state1:?}");
    // No swap: window 2 is never moved into window 1's old tile.
    assert_eq!(count(&after, "geometry:2:0,0,500x800"), 0, "{after:?}");
    // No restore: window 1 is never pulled back into its old tile.
    assert_eq!(count(&after, "geometry:1:0,0,500x800"), 0, "{after:?}");
    assert_eq!(count(&after, "geometry:1:"), 0, "{after:?}");
}

#[test]
fn a_drop_at_the_output_edge_is_outside_the_tiling_grid() {
    let mut fx = fixture(CONFIG);
    let mut inventory = snapshot();
    inventory.windows.truncate(1);
    // The point past the edge belongs to no other monitor.
    inventory.outputs.truncate(1);
    let dragged = rect(500, 100, 500, 800);
    inventory.windows[0].frame = dragged;
    inventory.windows[0].client = dragged;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared.held.lock().unwrap().insert(WindowId::new(1));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDragged {
            window: WindowId::new(1),
            frame: dragged,
        });
    fx.tick();

    fx.shared.held.lock().unwrap().clear();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window: WindowId::new(1),
            target: DropTarget::Position { x: 1000, y: 100 },
        });
    let after = fx.tick();

    assert!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .is_floating(),
        "drop on output's exclusive right edge must leave tiled state"
    );
    assert_eq!(count(&after, "geometry:1:"), 0, "{after:?}");
}

/// A pointer resize holds the window for its whole length, as the backend
/// reports it, not between two `WindowResizedByMouse` events (the contract
/// emits one per live step and one on release, alike). Under the drag the
/// window manager swallows a request for it, so a request then would only
/// spend the order's budget.
#[test]
fn a_long_pointer_resize_ends_with_the_window_back_on_its_tile() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\nmouse-resizes-windows: true\n");
    let clock = fx.manual_clock();
    let window = WindowId::new(1);

    // The user grabs window 1's corner: wider (a new main-pane ratio) and
    // shorter than its tile, which keeps the full height.
    let resized = rect(0, 0, 600, 700);
    let mut inventory = snapshot();
    inventory.windows[0].frame = resized;
    inventory.windows[0].client = resized;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared.held.lock().unwrap().insert(window);
    let resize = BackendEvent::WindowResizedByMouse {
        window,
        frame: resized,
    };
    fx.push_event(resize);
    let mut during = fx.tick();
    // The user keeps the button down, still, for 2.4 s.
    for _ in 0..12 {
        clock.advance(Duration::from_millis(200));
        during.extend(fx.tick());
        assert_eq!(divergence_of(&fx, 1), None, "{during:?}");
    }
    assert_eq!(count(&during, "swallowed:1"), 0, "{during:?}");
    assert_eq!(count(&during, "geometry:1:"), 0, "{during:?}");

    // Release: the backend lets the window go and reports the final frame.
    fx.shared.held.lock().unwrap().clear();
    fx.push_event(resize);
    let after = fx.tick();
    assert!(
        after.iter().any(|line| line == "geometry:1:0,0,600x800"),
        "{after:?}"
    );
    // The next inventory shows it back on its tile, and nothing diverges.
    clock.advance(RetryPolicy::default().settle_timeout);
    fx.tick();
    assert_eq!(
        fx.session.state().window(window).unwrap().observed.frame,
        Some(rect(0, 0, 600, 800))
    );
    assert_eq!(divergence_of(&fx, 1), None);
}

#[test]
fn a_minimized_tiled_window_is_never_corrected() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    // The user minimizes tiled window 1; the window manager keeps it off its
    // tile meanwhile.
    let mut inventory = snapshot();
    inventory.windows[0].state.iconic = tessera_core::observed::Observed::Known(true);
    inventory.windows[0].frame = off_plan_frame();
    inventory.windows[0].client = inventory.windows[0].frame;
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowStateChanged {
            window: WindowId::new(1),
            state: inventory.windows[0].state,
        });
    let mut sent = fx.tick();
    for _ in 0..4 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        sent.extend(fx.tick());
        assert_eq!(divergence_of(&fx, 1), None);
        assert!(
            !fx.session
                .last_reconciliation()
                .pending
                .contains(&WindowId::new(1))
        );
    }
    assert_eq!(count(&sent, "geometry:1:"), 0, "{sent:?}");
    // Its neighbour takes the room it left.
    assert!(
        sent.iter().any(|line| line == "geometry:2:0,0,1000x800"),
        "{sent:?}"
    );
}

#[test]
fn switching_workspace_drops_frame_orders_of_the_previous_workspace() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    // The user switches to workspace 1; the three windows stay on 0.
    let mut inventory = snapshot();
    inventory.workspace = BackendWorkspaceId::new(1);
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WorkspaceChanged(BackendWorkspaceId::new(1)));
    fx.tick();

    // The windows left behind are moved while the user is away.
    for window in &mut inventory.windows {
        window.frame = off_plan_frame();
        window.client = window.frame;
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    let mut sent = Vec::new();
    for _ in 0..4 {
        sent.extend(fx.tick());
        let reconciliation = fx.session.last_reconciliation();
        assert_eq!(reconciliation.corrections, vec![]);
        assert_eq!(reconciliation.divergences, vec![]);
        assert_eq!(reconciliation.pending, vec![]);
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
    assert_eq!(count(&sent, "geometry:"), 0, "{sent:?}");
}

#[test]
fn restoring_initial_geometry_goes_through_the_conciliator() {
    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    // Tiling moved windows 1 and 2; window 3 is alone on output B and still
    // sits at the frame it had when it first appeared.
    let mut inventory = snapshot();
    inventory.windows[0].frame = rect(0, 0, 1000, 400);
    inventory.windows[1].frame = rect(0, 400, 1000, 400);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.tick();

    fx.session.handle(Input::Shutdown).result.unwrap();

    assert_eq!(
        fx.session.last_reconciliation().corrections,
        vec![
            Correction::RequestFrame {
                window: WindowId::new(1),
                frame: rect(0, 0, 500, 800),
                movement: None,
            },
            Correction::RequestFrame {
                window: WindowId::new(2),
                frame: rect(500, 0, 500, 800),
                movement: None,
            },
        ]
    );
    assert_eq!(
        fx.shared.take(),
        vec![
            "geometry:1:0,0,500x800".to_owned(),
            "geometry:2:500,0,500x800".to_owned(),
        ]
    );
}
