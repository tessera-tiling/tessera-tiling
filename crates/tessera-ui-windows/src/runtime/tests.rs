// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui_platform_windows::Win32UiError;

/// `tessera --preferences` shows its window from the first activation the application gives.
#[test]
fn run_gives_the_first_activation_before_it_ends() {
    let adapter = Win32RuntimeAdapter::new();
    let activations = Rc::new(std::cell::Cell::new(0));
    let seen = Rc::clone(&activations);
    adapter.connect_activate(Rc::new(move || seen.set(seen.get() + 1)));
    adapter.quit();

    let status = adapter.run(&[]);

    assert_eq!(status, 0);
    assert_eq!(activations.get(), 1, "run activated the application once");
}

static DRAIN_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn runtime_adapter_conforms_to_the_failure_drain_contract() {
    let _lock = DRAIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let adapter = Win32RuntimeAdapter::new();
    adapter
        .errors
        .record(Win32UiError::HudOpen("access denied".into()));
    tessera_ui_test_support::conformance::runtime_failures_drain(&adapter);
}

#[test]
fn two_winui_callback_panics_drain_once_and_the_next_update_runs() {
    let _lock = DRAIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let adapter = Win32RuntimeAdapter::new();
    let _ = adapter.take_failures();

    assert_eq!(
        tessera_ui_platform_windows::guard::guarded_winui("winui update", -1, || {
            panic!("update boom")
        }),
        -1
    );
    assert_eq!(
        tessera_ui_platform_windows::guard::guarded_winui("winui view", -1, || {
            panic!("view boom")
        }),
        -1
    );

    let failures = adapter.take_failures();
    assert_eq!(failures.len(), 2);
    assert!(
        failures
            .iter()
            .all(|failure| failure.message_id.as_str() == "error-ui-winui-callback-panicked")
    );
    assert!(
        failures[0].reason.contains("winui update"),
        "{:?}",
        failures[0]
    );
    assert!(
        failures[0].reason.contains("update boom"),
        "{:?}",
        failures[0]
    );
    assert!(
        failures[1].reason.contains("winui view"),
        "{:?}",
        failures[1]
    );
    assert!(
        failures[1].reason.contains("view boom"),
        "{:?}",
        failures[1]
    );
    assert!(adapter.take_failures().is_empty());

    let mut updated = 0;
    let result = tessera_ui_platform_windows::guard::guarded_winui("winui update", 0, || {
        updated += 1;
        42
    });
    assert_eq!(result, 42);
    assert_eq!(updated, 1);
    assert!(adapter.take_failures().is_empty());
}

#[test]
fn winui_adapter_conforms_to_the_failure_drain_contract() {
    let _lock = DRAIN_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let adapter = WinUiRuntimeAdapter::new();
    adapter
        .inner
        .errors
        .record(Win32UiError::HudOpen("access denied".into()));
    tessera_ui_test_support::conformance::runtime_failures_drain(&adapter);
}
