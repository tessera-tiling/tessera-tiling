// SPDX-License-Identifier: GPL-3.0-or-later
//! What a configuration reload (`SIGHUP`, `systemctl --user reload`) does to
//! the language: the chain is resolved again against the new
//! file, and a changed answer switches the session and the interface, through
//! `reload_configuration`, the function the poll loop calls. A file whose
//! shortcuts cannot be registered still gets the whole reload.
//!
//! The running language is process-wide. Each session reads the switches of its
//! own thread with `Running::interface_locale`. The tests run in parallel.

#[allow(unused_imports)]
use crate::ui_and_parity::common;
use crate::ui_and_parity::running;
use common::env;
use common::*;
use running::Running;

use tessera_app::message_ids;
use tessera_app::wiring::{Reply, reload_configuration};

/// A session started in `language` over a file without `language` (so
/// `auto`), with a language listener in the place of the controller's.
///
/// The controller's listeners (session, HUD, tray) borrow the session
/// again, so a switch made while the reload still holds it would panic
/// here. This one only borrows it: the session itself must be
/// switched by the reload, not by a listener.
fn running(language: &'static str) -> Running {
    Running::speaking("", language, |_free, _locale| {})
}

#[test]
fn a_reload_puts_a_changed_language_in_force() {
    let running = running("en");
    let environment = env(&[("LANG", "en_US.UTF-8")]);

    running.write("language: pt-BR\n");
    let handled = reload_configuration(&running.session, &environment);

    assert!(
        matches!(handled.result, Ok(Reply::Reloaded(_))),
        "{handled:?}"
    );
    assert_eq!(running.locale(), "pt-BR", "the session follows the file");
    assert_eq!(
        running.interface_locale(),
        Some("pt-BR"),
        "the interface follows the file"
    );
    assert_eq!(
        *running.heard.borrow(),
        ["pt-BR"],
        "the listeners (HUD, tray, open window) are told once"
    );

    // `auto` hands the language back to the environment.
    running.write("language: auto\n");
    reload_configuration(&running.session, &environment)
        .result
        .unwrap();
    assert_eq!(running.locale(), "en");
    assert_eq!(running.interface_locale(), Some("en"));
    assert_eq!(*running.heard.borrow(), ["pt-BR", "en"]);
}

/// A reload that leaves the answer as it was switches nothing: `TESSERA_LANG`
/// outranks the file, so its language stays in force.
#[test]
fn tessera_lang_keeps_its_language_across_a_reload() {
    let running = running("en");
    let environment = env(&[("TESSERA_LANG", "en"), ("LANG", "pt_BR.UTF-8")]);

    running.write("language: pt-BR\n");
    reload_configuration(&running.session, &environment)
        .result
        .unwrap();

    assert_eq!(running.locale(), "en");
    assert_eq!(running.interface_locale(), Some("en"));
    assert!(running.heard.borrow().is_empty(), "nothing switched");
}

/// A file that cannot be read keeps the running configuration, and with it
/// the language in force, even one the running file would not select (picked
/// with `app.set-language`).
#[test]
fn a_refused_reload_keeps_the_language() {
    let running = running("pt-BR");
    let environment = env(&[("LANG", "en_US.UTF-8")]);

    running.write("language: en\nlayouts: [\n");
    let handled = reload_configuration(&running.session, &environment);

    assert!(handled.result.is_err(), "{handled:?}");
    assert_eq!(running.locale(), "pt-BR");
    assert_eq!(running.interface_locale(), Some("pt-BR"));
    assert!(running.heard.borrow().is_empty(), "nothing switched");
}

/// What the controller logged while `run` ran.
fn logged<R>(run: impl FnOnce() -> R) -> (R, String) {
    capture_logs("warn", run)
}

/// A binding that cannot be registered (here a modifier group the file never
/// defines) loads with a diagnostic and fails the registration, after the new
/// file is already in force. The reload goes on as the start does: the
/// failure is reported, the backend is observed, the layout pass runs, the
/// language the file selects comes into force, and the diagnostics that
/// explain the failure are returned.
#[test]
fn a_shortcut_that_cannot_register_does_not_stop_the_reload() {
    let running = running("en");
    let environment = env(&[("LANG", "en_US.UTF-8")]);
    // A window the session has not seen yet, off every layout frame: only an
    // observation followed by a layout pass places it.
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(13, 17, 500, 700)));
    *running.shared.inventory.lock().unwrap() = Some(inventory);
    running.shared.take();

    running
        .write("language: pt-BR\nlayouts:\n  - wide\n  - tall\nfocus-main: {mod: mod3, key: a}\n");
    let (handled, printed) = logged(|| reload_configuration(&running.session, &environment));
    let requests = running.shared.take();

    let diagnostics = match handled.result {
        Ok(Reply::Reloaded(diagnostics)) => diagnostics,
        other => panic!("the reload goes on past the registration: {other:?}"),
    };
    assert!(
        diagnostics.iter().any(
            |diagnostic| diagnostic.field.as_deref() == Some("focus-main")
                && diagnostic.detail == "mod3"
        ),
        "the diagnostic that explains the failure is returned: {diagnostics:?}"
    );
    assert!(
        printed.contains(message_ids::CONFIG_SHORTCUT.as_str()),
        "the registration failure is reported: {printed:?}"
    );
    assert_eq!(
        running.session.borrow().state().windows.len(),
        4,
        "the backend was observed again"
    );
    assert!(
        requests
            .iter()
            .any(|entry| entry.starts_with("geometry:4:")),
        "the layout pass placed the new window: {requests:?}"
    );
    assert_eq!(running.locale(), "pt-BR", "the file's language is in force");
    assert_eq!(running.interface_locale(), Some("pt-BR"));
    assert_eq!(*running.heard.borrow(), ["pt-BR"]);
}

/// The new file is in force before the windows are read, so everything that follows the file
/// follows it when that read fails: the language, an open preferences window and the
/// diagnostics that explain the file. The next tick switches nothing again.
#[test]
fn a_reload_that_cannot_read_the_windows_still_follows_the_file() {
    let running = running("en");
    let environment = env(&[("LANG", "en_US.UTF-8")]);
    running.session.borrow_mut().take_preferences_changes();

    running.write("language: pt-BR\nwindow-max-count: 7\nfocus-main: {mod: mod3, key: a}\n");
    *running.shared.faults.fail_snapshot.lock().unwrap() = true;
    let (handled, printed) = logged(|| reload_configuration(&running.session, &environment));

    assert!(handled.result.is_err(), "the failed read is reported");
    assert_eq!(running.session.borrow().config().window_max_count, 7);
    assert_eq!(running.locale(), "pt-BR", "the file's language is in force");
    assert_eq!(running.interface_locale(), Some("pt-BR"));
    assert_eq!(*running.heard.borrow(), ["pt-BR"]);
    assert_eq!(
        tessera_ui::preferences_refresh(running.session.borrow_mut().take_preferences_changes()),
        tessera_ui::PreferencesRefresh::Reread,
        "an open window reads the new file"
    );
    assert!(
        printed.contains("mod3"),
        "the diagnostic is reported: {printed:?}"
    );
}
