// SPDX-License-Identifier: GPL-3.0-or-later
//! The two appearances a chrome test runs a window in, and the sizes it opens it at.

use gtk4::glib;
use gtk4::prelude::*;

use crate::support::settle_until;

/// A phone-sized window (the compact form) and a desktop-sized one.
pub const WIDTHS: [i32; 2] = [430, 1120];
pub const HEIGHT: i32 = 780;

/// Forces the light or the dark scheme on the style of `window`, and waits until it applies.
pub fn force_scheme(window: &gtk4::ApplicationWindow, dark: bool) {
    if window.has_css_class("tessera-adw") {
        let adw =
            tessera_ui_linux_test_support::adwaita::widget_suite_look().expect("libadwaita look");
        let manager = adw.adw().style_manager().expect("a style manager");
        let value = manager.property_value("color-scheme");
        let class = glib::EnumClass::with_type(value.type_()).expect("an enum");
        let nick = if dark { "force-dark" } else { "force-light" };
        manager.set_property_from_value(
            "color-scheme",
            &class.value_by_nick(nick).expect("nick").to_value(&class),
        );
        settle_until("the style manager to follow", || {
            manager.property::<bool>("dark") == dark
        });
    } else if let Some(settings) = gtk4::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(dark);
    }
    crate::support::settle_layout();
}
