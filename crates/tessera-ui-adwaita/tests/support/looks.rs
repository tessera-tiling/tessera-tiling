// SPDX-License-Identifier: GPL-3.0-or-later
//! The looks of the providers this run draws with.

use std::rc::Rc;

use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};

use super::install_probe;
use super::probe::ADW_PROBE;

/// The looks of the providers this run draws with: plain GTK and, when the
/// library loads, libadwaita. Probing registers GTK types, so call it on the thread
/// `test_synced` keeps.
pub fn looks() -> Vec<(&'static str, Rc<dyn GtkLook>)> {
    let mut looks: Vec<(&'static str, Rc<dyn GtkLook>)> = vec![("gtk", Rc::new(PlainLook))];
    if let Some(look) = tessera_ui_linux_test_support::adwaita::widget_suite_look() {
        install_probe(&ADW_PROBE);
        looks.push(("adwaita", Rc::new(look)));
    }
    looks
}
