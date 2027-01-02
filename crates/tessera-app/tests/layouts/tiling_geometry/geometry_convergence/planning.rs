// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_frame_that_the_backend_clamps_becomes_a_recorded_divergence() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-hud-warning: true\n");
    // Window 1 leaves its tile, so the session asks for its frame again.
    let mut inventory = snapshot();
    inventory.windows[0].frame = off_plan_frame();
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.session.handle(Input::Tick).result.unwrap();
    // The clamp answers that request, and the inventory shows the window
    // where the window manager left it: an answer for another frame, or with
    // no request out, is a late one and explains nothing.
    inventory.windows[0].frame = rect(0, 0, 480, 800);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(clamped(1, rect(0, 0, 500, 800), rect(0, 0, 480, 800)));
    fx.session.handle(Input::Tick).result.unwrap();
    let summary = preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .unwrap();
    let clamped = summary
        .geometry_outcomes
        .iter()
        .filter(|outcome| outcome.status == SettleStatus::Clamped)
        .collect::<Vec<_>>();
    assert_eq!(clamped.len(), 1, "{:?}", summary.geometry_outcomes);
    assert_eq!(
        clamped[0],
        &SettleOutcome {
            window: WindowId::new(1),
            requested: rect(0, 0, 500, 800),
            effective: rect(0, 0, 480, 800),
            status: SettleStatus::Clamped,
        }
    );
}

#[test]
fn a_retile_whose_frames_are_already_observed_sends_no_frame_request() {
    let sent = retile_with_inventory_matching_plan(true);
    assert!(
        !sent.iter().any(|line| line.starts_with("geometry:")),
        "{sent:?}"
    );
}

#[test]
fn a_retile_whose_observed_frame_differs_sends_one_frame_request() {
    let sent = retile_with_inventory_matching_plan(false);
    let requests = sent
        .iter()
        .filter(|line| line.starts_with("geometry:"))
        .count();
    assert_eq!(requests, 1, "{sent:?}");
}

#[test]
fn identical_placements_are_not_resubmitted_on_the_next_tick() {
    let mut inventory = snapshot();
    inventory.windows.truncate(1);
    let mut fx = fixture_with("layouts:\n  - tall\n  - wide\n", Some(inventory.clone()));
    let placements = fx
        .session
        .state()
        .placements_for_output(
            fx.session
                .state()
                .work_areas()
                .keys()
                .next()
                .copied()
                .unwrap(),
        )
        .unwrap();
    let expected_frame = placements
        .iter()
        .find(|placement| placement.window == WindowId::new(1))
        .unwrap()
        .frame;
    for placement in placements {
        if let Some(window) = inventory
            .windows
            .iter_mut()
            .find(|window| window.window == placement.window)
        {
            window.frame = placement.frame;
            window.client = placement.frame;
        }
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared.take();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowFrameChanged {
            window: WindowId::new(1),
            frame: expected_frame,
        });
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        !fx.shared
            .take()
            .iter()
            .any(|line| line.starts_with("geometry:"))
    );
}

#[test]
fn a_floating_window_the_user_moves_stays_converged() {
    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .map(drop)
        .unwrap();
    let mut inventory = snapshot();
    // The window manager applied the tile the remaining windows got.
    for window in &mut inventory.windows {
        let tiled = fx.session.state().window(window.window).unwrap();
        if let Some(placement) = fx
            .session
            .state()
            .placements_for_output(tiled.output())
            .unwrap()
            .into_iter()
            .find(|placement| placement.window == window.window)
        {
            window.frame = placement.frame;
            window.client = placement.frame;
        }
    }
    inventory.windows[0].frame = rect(700, 300, 500, 400);
    inventory.windows[0].client = inventory.windows[0].frame;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowFrameChanged {
            window: WindowId::new(1),
            frame: rect(700, 300, 500, 400),
        });
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.divergences().is_empty());
}

#[test]
fn switching_workspace_does_not_carry_divergences_across_scopes() {
    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectWorkspace(WorkspaceId::new(1)),
    ))
    .map(drop)
    .unwrap();
    let mut inventory = snapshot();
    inventory.workspace = BackendWorkspaceId::new(1);
    for window in &mut inventory.windows {
        window.membership = BackendWorkspaceId::new(1).into();
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WorkspaceChanged(BackendWorkspaceId::new(1)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.divergences().is_empty());
}

#[test]
fn an_over_limit_window_is_overflow_not_tiled() {
    // Window 1 already fills output A, the tile the limit leaves it.
    let mut inventory = snapshot();
    inventory.windows[0].frame = rect(0, 0, 1000, 800);
    inventory.windows[0].client = inventory.windows[0].frame;
    let fx = fixture_with(
        "layouts:\n  - tall\n  - wide\nwindow-max-count: 1\n",
        Some(inventory),
    );
    // Window 1 sits on its tile. Window 2 is over the limit: its iconify
    // order went out with the first reconciliation, and the inventory does
    // not show it done yet; it has no frame order.
    assert_eq!(
        fx.session.divergences(),
        vec![Divergence {
            window: WindowId::new(2),
            kind: DivergenceKind::StillMapped,
            attempts: 1,
            exhausted: false,
        }]
    );
    assert!(fx.session.state().windows.contains_key(&WindowId::new(2)));
    let output = *fx.session.state().work_areas().keys().next().unwrap();
    let placements = fx.session.state().placements_for_output(output).unwrap();
    assert_eq!(placements.len(), 1);
    assert!(
        !placements
            .iter()
            .any(|placement| placement.window == WindowId::new(2))
    );
}

#[test]
fn a_new_tiled_window_keeps_its_intent_when_another_output_is_visited() {
    let mut fx = fixture(CONFIG);
    fx.every_window_goes_back();
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(20, 20, 500, 800)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.shared
            .take()
            .iter()
            .any(|line| line.starts_with("geometry:4:"))
    );
    // The window went back to its old frame: the next inventory contradicts
    // the answer for the exact plan actually sent.
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.divergences().iter().any(|divergence| {
        divergence.window == WindowId::new(4)
            && matches!(divergence.kind, DivergenceKind::FrameMismatch { .. })
    }));
}
