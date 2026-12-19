// SPDX-License-Identifier: GPL-3.0-or-later
#[cfg(not(target_os = "macos"))]
use std::cell::RefCell;
use std::rc::Rc;
use tessera_ui::application::ActionBus;
#[cfg(target_os = "macos")]
use tessera_ui::application::{AppLifecycle, PreferencesHost};
#[cfg(not(target_os = "macos"))]
use tessera_ui::application::{Clipboard, Timers};
use tessera_ui::stacking::Presentation;
#[cfg(target_os = "macos")]
use tessera_ui::{preferences::OpenWindows, view_model::UiModel};
use tessera_ui_macos::{AppKitHudSurface, AppKitRuntimeAdapter};

/// Off macOS the clipboard answers with a catalog failure, not a fixed English line.
#[cfg(not(target_os = "macos"))]
#[test]
fn non_macos_clipboard_failure_uses_a_catalog_id() {
    let adapter = AppKitRuntimeAdapter::new();
    let slot = Rc::new(RefCell::new(None));
    let sink = Rc::clone(&slot);
    adapter.copy_to_clipboard(
        "report",
        Box::new(move |result| *sink.borrow_mut() = Some(result)),
    );
    let failure = slot.take().unwrap().unwrap_err();
    assert_eq!(
        failure.message_id,
        tessera_i18n::ids::ERROR_UI_CLIPBOARD_FAILED
    );
}

/// The reload comes from outside (`tessera service reload`): the window is rebuilt where
/// it is, so Tessera does not activate or raise it; a request of the user does.
#[test]
fn only_a_request_of_the_user_activates_tessera() {
    assert!(Presentation::user_requested().activates());
    assert!(!Presentation::rebuilt().activates());
}

#[cfg(not(target_os = "macos"))]
#[test]
fn register_wake_refuses_with_typed_unsupported_error() {
    let adapter = AppKitRuntimeAdapter::new();
    let result = adapter.register_wake(Box::new(|| true));
    assert!(matches!(
        result,
        Err(tessera_ui::UiRuntimeError::Unsupported)
    ));
}

#[cfg(all(unix, not(target_os = "macos")))]
#[test]
fn once_after_is_not_run_early_off_macos() {
    let ran = std::rc::Rc::new(std::cell::Cell::new(false));
    let flag = std::rc::Rc::clone(&ran);
    AppKitRuntimeAdapter::new().once_after(
        std::time::Duration::from_secs(1),
        Box::new(move || flag.set(true)),
    );
    assert!(
        !ran.get(),
        "the stub ran a delayed callback before its delay"
    );
}

/// The HUD surface owns AppKit objects, so it must stay `!Send` on every target:
/// if a field change made it `Send`, the two blanket impls below would be ambiguous
/// and this test would stop compiling.
#[test]
fn hud_surface_is_not_send() {
    trait AmbiguousIfSend<A> {
        fn check() {}
    }
    impl<T: ?Sized> AmbiguousIfSend<()> for T {}
    struct IsSend;
    impl<T: ?Sized + Send> AmbiguousIfSend<IsSend> for T {}
    <AppKitHudSurface as AmbiguousIfSend<_>>::check();
}

#[cfg(target_os = "macos")]
fn configured_adapter() -> AppKitRuntimeAdapter {
    let adapter = AppKitRuntimeAdapter::new();
    let model = UiModel::for_locale("en").preferences;
    let shown = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || shown.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter
}

#[cfg(target_os = "macos")]
#[test]
fn a_reload_is_answered_and_opens_no_window_by_itself() {
    let adapter = configured_adapter();
    assert!(adapter.has_action(tessera_ui::PREFERENCES_RELOADED_ACTION));
    adapter.activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION);
    assert!(
        adapter.take_failures().is_empty(),
        "no window was asked for"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn the_tray_can_ask_to_restore_layouts() {
    let adapter = configured_adapter();
    assert!(adapter.has_action(tessera_ui::RESET_LAYOUTS_ACTION));
    adapter.activate_action(tessera_ui::RESET_LAYOUTS_ACTION);
    let failures = adapter.take_failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(
        failures[0].message_id,
        tessera_i18n::ids::ERROR_UI_MACOS_PREFERENCES_OPEN
    );
}

#[cfg(target_os = "macos")]
#[test]
fn a_preferences_window_that_cannot_open_is_handed_to_take_failures() {
    let adapter = configured_adapter();
    assert!(adapter.take_failures().is_empty());
    // A test thread is not the main thread: AppKit refuses the window.
    adapter.activate_action(tessera_ui::PREFERENCES_ACTION);
    let failures = adapter.take_failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(
        failures[0].message_id,
        tessera_i18n::ids::ERROR_UI_MACOS_PREFERENCES_OPEN
    );
    assert!(adapter.take_failures().is_empty(), "the drain empties it");
}

#[test]
fn a_reopen_request_runs_the_preferences_action_even_when_it_registers_actions() {
    let adapter = Rc::new(AppKitRuntimeAdapter::new());
    let opened = Rc::new(std::cell::Cell::new(0));
    adapter.add_action(tessera_ui::PREFERENCES_ACTION, {
        let opened = Rc::clone(&opened);
        let adapter = Rc::downgrade(&adapter);
        Rc::new(move || {
            opened.set(opened.get() + 1);
            adapter
                .upgrade()
                .unwrap()
                .add_action("late", Rc::new(|| {}));
        })
    });
    adapter.activate_action(tessera_ui::PREFERENCES_ACTION);
    adapter.activate_action("not-registered");
    assert_eq!(opened.get(), 1);
    assert!(adapter.has_action("late"));
}
