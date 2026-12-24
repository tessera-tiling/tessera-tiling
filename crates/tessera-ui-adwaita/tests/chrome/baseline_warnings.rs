// SPDX-License-Identifier: GPL-3.0-or-later
//! Opening the libadwaita preferences window logs no `Gtk-WARNING` or
//! `Gtk-CRITICAL` of Tessera's making, and no other page logs a critical: the warnings of the whole run, captured
//! through GLib's log writer, are within the list below. A warning that is not
//! in the list fails the test, so a new one cannot become the baseline unseen.
//! Needs a display (the `x11` live session).

use crate::support;
use crate::support::DISPLAY_PROFILES;
use crate::support::test_env;

/// The warnings the run may log, as `domain: message` with pointers elided: none of
/// them is Tessera's to fix.
///
/// Tessera's own layout once logged `GtkBox ... reported baselines of minimum 49 and
/// natural 49, but sizes of minimum 48 and natural 86` on every shortcut row (a
/// centered label beside a wrapping flow box in the row's suffix); that is fixed and
/// must not come back, so it is not listed.
const LIBRARY_WARNINGS: &[&str] = &[
    // GIO's settings backend (dconf), opened by libadwaita's `AdwSettings`, when the
    // process has no session bus: the private test profiles `x11-bare` and `x11`.
    // With a bus (profile `all`, or a desktop session) it is not logged.
    "Gtk: Unable to acquire session bus: Could not connect: No such file or directory",
    // GDK's portal probe, when the process has a session bus where `xdg-desktop-portal`
    // activates but no backend implements the Inhibit interface: the private test
    // profiles `all` and `gate`. Logged by GDK, no Tessera code touches the portal.
    "Gdk: Cannot get portal org.freedesktop.portal.Inhibit version: GDBus.Error:org.freedesktop.DBus.Error.InvalidArgs: No such interface “org.freedesktop.portal.Inhibit”",
    // GDK's Vulkan renderer probe, on a host whose GPU render node the session user may not
    // open (the VM guests): GDK logs it and falls back to its GL renderer.
    "Gdk: Vulkan: ../src/intel/vulkan/anv_physical_device.c:2836: Unable to open device /dev/dri/renderD128: Permission denied (VK_ERROR_INCOMPATIBLE_DRIVER)",
];

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;

use crate::support::{pump_for, wait_until};

/// The warning as `domain: message`, pointers elided.
fn normalized(logged: &support::warnings::Logged) -> String {
    let mut text = format!("{}: ", logged.domain);
    let mut rest = logged.message.as_str();
    while let Some(start) = rest.find("0x") {
        text.push_str(&rest[..start]);
        text.push_str("0x…");
        let digits = rest[start + 2..]
            .find(|c: char| !c.is_ascii_hexdigit())
            .map_or(rest.len(), |end| start + 2 + end);
        rest = &rest[digits..];
    }
    text.push_str(rest);
    text
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_libadwaita_preferences_window_logs_only_the_expected_warnings() {
    if !test_env::require_profile(
        "the_libadwaita_preferences_window_logs_only_the_expected_warnings",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun(
        "the_libadwaita_preferences_window_logs_only_the_expected_warnings",
    ) {
        return;
    }
    let logged: Vec<String> = crate::support::synced(|| {
        // The mark stands on the GTK worker: other tests run on it one at a time, so only
        // this test's own warnings fall after it.
        let mark = support::warnings::mark();
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.AdwBaselineWarnings");

        let look = tessera_ui_linux_test_support::adwaita::widget_suite_look()
            .expect("libadwaita look is available");
        look.adw().init().expect("libadwaita initializes");
        let look: Rc<dyn GtkLook> = Rc::new(look);
        let model = PreferencesModel::from_config(
            Settings::default(),
            &tessera_i18n::Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE),
        );
        let snapshot = model.clone();
        configure_application_with_look(
            &app,
            look,
            model,
            PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(()))),
        );
        app.activate_action("preferences", None);
        assert!(wait_until(|| app.windows().len() == 1));
        let window = app.windows()[0].clone();
        let width = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width() as i32;
        crate::set_content_size(&window, width, 760);
        window.present();
        assert!(
            wait_until(|| window.width() == width),
            "window content reaches its fixed width"
        );
        pump_for(std::time::Duration::from_millis(1500));
        let first_page = support::warnings::since(mark);
        // A page builds its rows when it is first shown.
        let pages = support::warnings::mark();
        for section in SectionId::all() {
            app.activate_action(&preferences_page_action(*section), None);
            pump_for(std::time::Duration::from_millis(300));
        }
        let criticals = support::warnings::since_matching(pages, |level| {
            level == gtk4::glib::LogLevel::Critical
        });
        first_page
            .iter()
            .chain(&criticals)
            .map(normalized)
            .collect()
    });
    let mut distinct: Vec<&str> = logged.iter().map(String::as_str).collect();
    distinct.sort_unstable();
    distinct.dedup();
    let unexpected: Vec<&str> = distinct
        .iter()
        .copied()
        .filter(|warning| !LIBRARY_WARNINGS.contains(warning))
        .collect();
    assert!(
        unexpected.is_empty(),
        "warnings of the libadwaita preferences window outside the library's own: {unexpected:#?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn welcome_refresh_keeps_the_default_without_criticals() {
    if !support::require_adwaita_display("welcome_refresh_keeps_the_default_without_criticals") {
        return;
    }
    support::synced(|| {
        let mark = support::warnings::mark();
        let app = support::application("app.tesseratiling.AdwWelcomeRefresh");
        let look = support::adwaita_look();
        let mut model = PreferencesModel::from_config(
            Settings::default(),
            &tessera_i18n::Localizer::with_locale("en"),
        );
        model.welcome = Some(tessera_ui::preferences::Welcome {
            can_arrange: true,
            start_at_login: Some(true),
            needs_permission: false,
        });
        let snapshot = model.clone();
        configure_application_with_look(
            &app,
            look,
            model,
            PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(()))),
        );
        app.activate_action("preferences", None);
        let window = app.windows().pop().expect("Welcome opened");
        assert_eq!(
            window.title().as_deref(),
            Some(support::en("ui-welcome-title").as_str())
        );
        // Refresh before the first after-paint.
        app.activate_action(tessera_ui::SESSION_CHANGED_ACTION, None);
        support::settle();
        let kept = window.default_widget().expect("a refresh keeps a default");
        assert!(kept.is_ancestor(&window));
        drop(kept);
        app.activate_action("preferences", None);
        assert!(wait_until(|| window.is_mapped()));

        let old = window.default_widget().expect("Welcome has a default");
        app.activate_action("preferences", None);
        let current = window.default_widget().expect("Welcome keeps its default");
        assert_eq!(current, old);
        assert!(current.is_ancestor(&window));
        window.destroy();
        support::settle();
        let criticals: Vec<_> = support::warnings::since_matching(mark, |level| {
            level == gtk4::glib::LogLevel::Critical
        })
        .into_iter()
        .filter(|entry| matches!(entry.domain.as_str(), "Gtk" | "GLib-GObject"))
        .collect();
        assert!(criticals.is_empty(), "Welcome logged {criticals:#?}");
    });
}
