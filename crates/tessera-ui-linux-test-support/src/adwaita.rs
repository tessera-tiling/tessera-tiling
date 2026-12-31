// SPDX-License-Identifier: GPL-3.0-or-later
//! Helpers for tests exercising the libadwaita look.

mod libadwaita_unrun;
pub mod probe;
mod suite;

pub use libadwaita_unrun::libadwaita_or_unrun;
pub use suite::{
    PlainGtkStandIn, libadwaita_expected, resolve_look, suite_library, suite_look_with,
    suite_trust, theme_named_color, widget_suite_look,
};

use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

use crate::gtk::install_probe;
use probe::ADW_PROBE;

/// The initialized libadwaita look. A test calls it only after `libadwaita_or_unrun`
/// let it through, so a missing library here is a harness bug, not a skip.
pub fn adwaita_look() -> Rc<dyn GtkLook> {
    let look = widget_suite_look().expect("libadwaita look is available");
    look.adw().init().expect("libadwaita initializes");
    install_probe(&ADW_PROBE);
    Rc::new(look)
}

/// Puts libadwaita in the dark or the light scheme.
pub fn adwaita_scheme(dark: bool) {
    let look = widget_suite_look().expect("libadwaita look is available");
    let manager = look.adw().style_manager().expect("a style manager");
    let value = manager.property_value("color-scheme");
    let class = glib::EnumClass::with_type(value.type_()).expect("an enum");
    let nick = if dark { "force-dark" } else { "force-light" };
    let scheme = class.to_value_by_nick(nick).expect("the scheme");
    manager.set_property_from_value("color-scheme", &scheme);
}
