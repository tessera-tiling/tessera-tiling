// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window follows the theme through the process-wide settings,
//! which outlive every window. The language change rebuilds the window, so
//! each destroyed window must take its listeners off the settings, or every
//! rebuild leaves dead handlers that run on each theme change.
//!
//! This binary holds one test, so the only listeners on the theme properties
//! are the window's own. Run it with the `x11` live session runs `cargo test
//! -p tessera-ui-gtk --test preferences_navigation_settings`.

use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::present_preferences;

use crate::support;

/// Whether a handler listens to a change of the theme name or the dark preference.
fn theme_listeners_connected() -> bool {
    let settings = gtk4::Settings::default().expect("GTK settings are available");
    let notify = gtk4::glib::subclass::SignalId::lookup("notify", gtk4::Settings::static_type())
        .expect("GObject declares notify");
    // GTK itself keeps a handler on `gtk-theme-name` for the style of any shown window, so only
    // the dark preference tells the window's own listeners from the toolkit's (the window
    // connects both with the one disconnect: its dark preference is gone when its listeners are).
    ["gtk-application-prefer-dark-theme"]
        .into_iter()
        .any(|property| {
            gtk4::glib::signal::signal_has_handler_pending(
                &settings,
                notify,
                Some(gtk4::glib::Quark::from_str(property)),
                true,
            )
        })
}

const CHILD_ENV: &str = "TESSERA_NAV_SETTINGS_CHILD";

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_destroyed_preferences_window_disconnects_from_the_theme_settings() {
    if std::env::var_os(CHILD_ENV).is_none() {
        let exe = std::env::current_exe().expect("current test binary");
        let output = std::process::Command::new(exe)
            .env(CHILD_ENV, "1")
            .args([
                "--exact",
                "--include-ignored",
                "preferences_navigation_settings::a_destroyed_preferences_window_disconnects_from_the_theme_settings",
                "--nocapture",
            ])
            .output()
            .expect("spawn isolated settings test");
        assert!(
            output.status.success(),
            "isolated settings test failed:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    }

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        assert!(
            !theme_listeners_connected(),
            "the check needs a process without theme listeners"
        );
        let app = support::application("app.tesseratiling.test.navigation_settings");
        let model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("en"),
        );
        let window = present_preferences(&app, &PlainLook, &model, Rc::new(|_| {}));
        assert!(
            theme_listeners_connected(),
            "the window listens to the theme, or the disconnect check proves nothing"
        );

        // The widget is disposed once its last holder lets go; a destroyed
        // window only drops the toplevel list's reference.
        window.destroy();
        drop(window);

        // The pages go when the main loop has run the disposals the destroy queued.
        assert!(
            support::wait_until_within(Duration::from_secs(2), || !theme_listeners_connected()),
            "a destroyed preferences window must disconnect its theme listeners from the settings"
        );
    });
}
