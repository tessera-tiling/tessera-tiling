// SPDX-License-Identifier: GPL-3.0-or-later
//! The style-manager session of the theme tests: the libadwaita look, its loader and a test
//! application, and the check that a theme forces its scheme.

use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui_adwaita::platform::color_scheme::{ColorScheme, local_from};
use tessera_ui_adwaita::platform::loader::Adw;
use tessera_ui_adwaita::runtime::start;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

use super::{NoPortal, wait_until};

#[path = "application.rs"]
mod application_of;
pub use application_of::application;

/// The libadwaita look, its loader and a test application of the test binary `prefix`.
pub fn style_session(prefix: &str, name: &str) -> (Adw, Rc<dyn GtkLook>, gtk4::Application) {
    gtk4::init().expect("GTK display is available");
    let look = tessera_ui_linux_test_support::adwaita::widget_suite_look()
        .expect("libadwaita look is available");
    let adw = look.adw();
    let app = application(prefix, name);
    (adw, Rc::new(look), app)
}

fn nick(manager: &glib::Object) -> Option<String> {
    glib::EnumValue::from_value(&manager.property_value("color-scheme"))
        .map(|(_, value)| value.nick().to_owned())
}

/// Resolves `theme` without portal, applies it, and checks the style manager.
pub fn apply_and_check(adw: &Adw, theme: &'static str, scheme: ColorScheme) {
    let source = NoPortal(theme);
    assert_eq!(local_from(&source), scheme, "{theme} resolves");
    start(adw, tessera_ui::color_scheme::SchemeChoice::System, &source).expect("libadwaita starts");
    let manager = adw.style_manager().expect("a style manager");
    let dark = scheme == ColorScheme::Dark;
    assert_eq!(
        nick(&manager).as_deref(),
        Some(if dark { "force-dark" } else { "default" }),
        "{theme} forces its scheme"
    );
    assert!(
        wait_until(|| manager.property::<bool>("dark") == dark),
        "{theme}: the style manager is {}",
        if dark { "dark" } else { "light" }
    );
}
