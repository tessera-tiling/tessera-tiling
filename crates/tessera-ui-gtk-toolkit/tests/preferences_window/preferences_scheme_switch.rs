// SPDX-License-Identifier: GPL-3.0-or-later
//! A light/dark switch while Preferences is open: the GNOME portal flips GTK's
//! `gtk-interface-color-scheme` (GTK 4.20; GTK 4.18 flips `gtk-application-prefer-dark-theme`),
//! and the window follows it live, with every look.
//!
//! Run under the virtual display: the `gnome-wayland` live session runs `cargo test -p tessera-ui-gtk
//! --test preferences_window preferences_scheme_switch::`.
use crate::support;
use crate::support::{each_look, new_pages};
use gtk4::glib;
use gtk4::prelude::*;

/// Sets the scheme the way the desktop makes it reach GTK: `gtk-interface-color-scheme` (2 is
/// dark, 3 is light, `GtkInterfaceColorScheme`) from GTK 4.20, where it is the portal's setting.
/// GTK 4.18 has no such property: its portal flips `gtk-application-prefer-dark-theme`.
fn set_scheme(settings: &gtk4::Settings, dark: bool) {
    let Some(property) = settings.find_property("gtk-interface-color-scheme") else {
        settings.set_gtk_application_prefer_dark_theme(dark);
        return;
    };
    let value = glib::EnumClass::with_type(property.value_type())
        .unwrap()
        .to_value(if dark { 2 } else { 3 })
        .expect("enum value");
    settings.set_property_from_value("gtk-interface-color-scheme", &value);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_follows_a_live_colour_scheme_switch() {
    each_look(|style, look| {
        let settings = gtk4::Settings::default().expect("settings");
        let page = new_pages(look.clone())
            .id(&format!("scheme-switch-{style}"))
            .open();
        support::settle_layout();
        set_scheme(&settings, true);
        support::settle_layout();
        assert!(
            page.window.has_css_class("tessera-dark"),
            "{style}: dark after the switch"
        );
        set_scheme(&settings, false);
        support::settle_layout();
        assert!(
            !page.window.has_css_class("tessera-dark"),
            "{style}: light after the switch back"
        );
    });
}

/// Three dark/light rounds in a row, by the settings and by the provider's own answer: the
/// class follows the last answer every time, not the stylesheet the round before left behind.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn three_dark_light_rounds_leave_the_window_in_step_with_the_last_answer() {
    each_look(|style, look| {
        let settings = gtk4::Settings::default().expect("settings");
        let page = new_pages(look.clone())
            .id(&format!("scheme-rounds-{style}"))
            .open();
        support::settle_layout();
        for round in 1..=3 {
            set_scheme(&settings, true);
            support::settle_layout();
            assert!(
                page.window.has_css_class("tessera-dark"),
                "{style}: dark in round {round}"
            );
            set_scheme(&settings, false);
            support::settle_layout();
            assert!(
                !page.window.has_css_class("tessera-dark"),
                "{style}: light in round {round}"
            );
            tessera_ui_gtk_toolkit::preferences::set_provider_dark(&page.window, true);
            support::settle_layout();
            assert!(
                page.window.has_css_class("tessera-dark"),
                "{style}: provider dark in round {round}"
            );
            tessera_ui_gtk_toolkit::preferences::set_provider_dark(&page.window, false);
            support::settle_layout();
            assert!(
                !page.window.has_css_class("tessera-dark"),
                "{style}: provider light in round {round}"
            );
        }
    });
}
