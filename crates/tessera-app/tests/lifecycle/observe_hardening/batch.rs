// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// One tick carrying `first`, then the appearance of window 4.
fn shortcut_then_window_four(fx: &Fixture, first: ShortcutAction) {
    *fx.shared.inventory.lock().unwrap() = Some(inventory_with_window_four());
    let mut events = fx.shared.events.lock().unwrap();
    events.push(BackendEvent::ShortcutTriggered(first));
    events.push(BackendEvent::WindowAppeared(WindowId::new(4)));
}

#[test]
fn a_failing_shortcut_does_not_drop_the_rest_of_its_batch() {
    let mut fx = fixture(CONFIG);
    *fx.shared.faults.fail_sticky.lock().unwrap() = true;
    shortcut_then_window_four(&fx, ShortcutAction::ToggleSticky);

    let error = fx.session.handle(Input::Tick).result.unwrap_err();

    // The failure is still the tick's, once the batch was applied.
    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::OPERATION_REQUEST_FAILED
    );
    assert!(error.detail().unwrap().contains("mock sticky refused"));
    assert!(fx.session.state().window(WindowId::new(4)).is_some());
    let log = fx.shared.take();
    assert!(
        log.iter().any(|entry| entry.starts_with("geometry:4:")),
        "the window that appeared in the same batch is tiled: {log:?}"
    );
}

#[test]
fn a_failing_hover_focus_does_not_drop_the_rest_of_its_batch() {
    let mut fx = fixture(CONFIG);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::ShortcutTriggered(
            ShortcutAction::ToggleFocusFollowsMouse,
        ));
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();
    *fx.shared.faults.fail_focus_protocol.lock().unwrap() = true;
    *fx.shared.inventory.lock().unwrap() = Some(inventory_with_window_four());
    {
        let mut events = fx.shared.events.lock().unwrap();
        events.push(BackendEvent::PointerEntered(WindowId::new(2)));
        events.push(BackendEvent::WindowAppeared(WindowId::new(4)));
    }

    let error = fx.session.handle(Input::Tick).result.unwrap_err();

    assert!(error.detail().unwrap().contains("mock focus lost"));
    assert!(fx.session.state().window(WindowId::new(4)).is_some());
    let log = fx.shared.take();
    assert!(
        log.iter().any(|entry| entry.starts_with("geometry:4:")),
        "the window that appeared in the same batch is tiled: {log:?}"
    );
}

#[test]
fn a_shortcut_without_a_command_is_not_a_backend_failure() {
    let mut fx = fixture(CONFIG);
    // `focus-screen-0` names no output: the registry has no command for it.
    shortcut_then_window_four(&fx, ShortcutAction::FocusOutput(0));

    fx.session
        .handle(Input::Tick)
        .result
        .expect("a usage error does not fail the tick");

    let log = fx.shared.take();
    assert!(
        log.iter().any(|entry| entry.starts_with("geometry:4:")),
        "the window that appeared in the same batch is tiled: {log:?}"
    );
}
