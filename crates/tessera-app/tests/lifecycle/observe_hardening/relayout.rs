// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_tick_without_snapshot_still_applies_its_events() {
    let mut fx = fixture(CONFIG);
    let window = WindowId::new(1);
    assert!(!fx.session.state().window(window).unwrap().is_floating());
    *fx.shared.faults.fail_snapshot.lock().unwrap() = true;
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::ShortcutTriggered(ShortcutAction::ToggleFloat));

    fx.session
        .handle(Input::Tick)
        .result
        .expect("a tick without an inventory still applies its events");

    // The chord was applied: the active window floats and its neighbour
    // takes the freed space.
    assert!(fx.session.state().window(window).unwrap().is_floating());
    assert!(
        fx.shared
            .take()
            .iter()
            .any(|entry| entry.starts_with("geometry:2:")),
        "the remaining tiled window must be re-placed"
    );
    // The observation waited: the inventory is the one seen before, and the
    // summary says why.
    assert_eq!(fx.session.state().windows.len(), 3);
    let failures = summary(&fx.session).observation_failures;
    assert!(
        failure_detail(
            &failures,
            observation_stage_message_id(tessera_backend::ObservationStage::Snapshot),
        )
        .is_some_and(|detail| detail.contains("mock inventory lost")),
        "{failures:?}"
    );

    // The next tick with an inventory observes again, and the failure was
    // only that tick's.
    *fx.shared.faults.fail_snapshot.lock().unwrap() = false;
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.state().window(window).unwrap().is_floating());
    let failures = failures_except_metadata_stage(&fx.session);
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn a_relayout_owed_by_a_tick_without_inventory_runs_once_the_inventory_returns() {
    let mut fx = fixture(CONFIG);
    // The fake window manager applies the frames it answers, so only a new
    // plan, never a retry of an unconfirmed frame, sends anything later.
    *fx.shared.apply_frames.lock().unwrap() = true;
    *fx.shared.faults.fail_snapshot.lock().unwrap() = true;
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.session.handle(Input::Tick).result.unwrap();
    // The window is not known yet: the tick had no inventory to observe it.
    assert!(fx.session.state().window(WindowId::new(4)).is_none());
    fx.shared.take();

    // The inventory returns on a tick that carries no event of its own: the
    // event that announced the window was drained by the failed tick.
    *fx.shared.faults.fail_snapshot.lock().unwrap() = false;
    *fx.shared.inventory.lock().unwrap() = Some(inventory_with_window_four());
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.state().window(WindowId::new(4)).is_some());
    let log = fx.shared.take();
    assert!(
        log.iter().any(|entry| entry.starts_with("geometry:4:")),
        "the window announced by the failed tick must be tiled: {log:?}"
    );

    // The debt was paid once. Output A shrinks without any event: its work area
    // is clipped to the smaller output, which owes one relayout of its own.
    let mut inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
    inventory.outputs[0].frame = Some(rect(0, 0, 800, 800));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.session.handle(Input::Tick).result.unwrap();
    let log = fx.shared.take();
    assert!(
        log.iter().any(|entry| entry.starts_with("geometry:")),
        "the clipped work area must retile: {log:?}"
    );
    // Nothing changed since: a tick that sends no frame did not retile.
    fx.session.handle(Input::Tick).result.unwrap();
    let log = fx.shared.take();
    assert!(
        !log.iter().any(|entry| entry.starts_with("geometry:")),
        "the relayout must not repeat: {log:?}"
    );
}

#[test]
fn a_tick_without_inventory_and_without_relayout_events_owes_no_relayout() {
    let mut fx = fixture(CONFIG);
    *fx.shared.faults.fail_snapshot.lock().unwrap() = true;
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::PointerEntered(WindowId::new(2)));
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    // The inventory returns unchanged: no window came or went, so nothing
    // asked for a relayout.
    *fx.shared.faults.fail_snapshot.lock().unwrap() = false;
    fx.session.handle(Input::Tick).result.unwrap();
    let log = fx.shared.take();
    assert!(
        !log.iter().any(|entry| entry.starts_with("geometry:")),
        "nothing asked for a relayout: {log:?}"
    );
}

#[test]
fn a_tick_without_inventory_is_reported_as_an_inventory_failure_until_one_returns() {
    let mut fx = fixture(CONFIG);
    assert!(fx.session.inventory_failure().is_none());

    // An idle tick and a tick that carries an event both lack the inventory.
    *fx.shared.faults.fail_snapshot.lock().unwrap() = true;
    for event in [None, Some(BackendEvent::PointerEntered(WindowId::new(2)))] {
        if let Some(event) = event {
            fx.push_event(event);
        }
        fx.session
            .handle(Input::Tick)
            .result
            .expect("the tick itself succeeds: its events were applied");
        let error = fx
            .session
            .inventory_failure()
            .expect("the tick observed nothing");
        assert_eq!(
            error.message_id(),
            tessera_app::message_ids::BACKEND_RUNTIME
        );
        assert!(
            error
                .detail()
                .is_some_and(|d| d.contains("mock inventory lost")),
            "{error:?}"
        );
    }

    // The failure belongs to its tick: the next inventory clears it.
    *fx.shared.faults.fail_snapshot.lock().unwrap() = false;
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.inventory_failure().is_none());
}

#[test]
fn a_tick_without_inventory_sends_no_correction() {
    let mut fx = fixture(CONFIG);
    let clock = fx.manual_clock();
    // Window 1 leaves its tile, so the session asks for its frame again.
    let mut inventory = snapshot();
    inventory.windows[0].frame = off_plan_frame();
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    let log = fx.tick();
    assert!(
        log.iter().any(|entry| entry.starts_with("geometry:1:")),
        "{log:?}"
    );

    // The request's deadline passes, but the next tick reads no inventory:
    // there is nothing new to judge the request against, so nothing is sent.
    clock.advance(std::time::Duration::from_secs(10));
    *fx.shared.faults.fail_snapshot.lock().unwrap() = true;
    let log = fx.tick();
    assert!(
        !log.iter().any(|entry| entry.starts_with("geometry:")),
        "a tick without an inventory reconciled a stale observation: {log:?}"
    );

    // With the inventory back, the conciliator retries.
    *fx.shared.faults.fail_snapshot.lock().unwrap() = false;
    let log = fx.tick();
    assert!(
        log.iter().any(|entry| entry.starts_with("geometry:1:")),
        "{log:?}"
    );
}

#[test]
fn a_new_window_does_not_disturb_the_tiling_order_the_user_keeps() {
    let mut fx = fixture(CONFIG);
    // The first observation seeds the order the backend reported.
    *fx.shared.inventory.lock().unwrap() = Some(snapshot());
    fx.tick();
    let out_a = fx.session.state().ordered_outputs()[0];
    assert_eq!(
        fx.session
            .state()
            .area_members(fx.session.state().workspace, out_a)
            .into_iter()
            .map(WindowId::raw)
            .collect::<Vec<_>>(),
        [1, 2]
    );

    // The backend reports the windows in another order, with a new one.
    let mut inventory = snapshot();
    inventory.windows = vec![
        window(3, SCREEN_B, rect(1000, 0, 1000, 800)),
        window(1, SCREEN_A, rect(0, 0, 500, 800)),
        window(4, SCREEN_A, rect(500, 0, 500, 800)),
        window(2, SCREEN_A, rect(500, 0, 500, 800)),
    ];
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.tick();

    // The known windows keep the place the user gave them; the new one comes
    // last.
    assert_eq!(
        fx.session
            .state()
            .area_members(fx.session.state().workspace, out_a)
            .into_iter()
            .map(WindowId::raw)
            .collect::<Vec<_>>(),
        [1, 2, 4]
    );
}
