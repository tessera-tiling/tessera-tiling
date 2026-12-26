// SPDX-License-Identifier: GPL-3.0-or-later
//! Whether this screen can hold a window of a given width, the one precondition every width case
//! shares. Included where it is needed (the narrow-width fixture and the tests that open their
//! window another way), so no copy of it is dead.

use gtk4::prelude::*;

/// Whether this screen can hold a window of `width` pixels. [`hold_width`] holds a window at the
/// width of its monitor's work area when that is narrower, so a screen without the room cannot
/// open the case's window at all: such a run prints its UNRUN line and exits 3, never a pass.
///
/// [`hold_width`]: tessera_ui_gtk_toolkit::preferences::hold_width
pub fn require_room(id: &str, width: i32) {
    gtk4::init().expect("GTK display is available");
    let room = gtk4::gdk::Display::default().map_or(0, |display| {
        let monitors = display.monitors();
        (0..monitors.n_items())
            .filter_map(|index| monitors.item(index))
            .filter_map(|monitor| monitor.downcast::<gtk4::gdk::Monitor>().ok())
            .map(|monitor| tessera_ui_gtk_toolkit::preferences::work_area(&monitor).width())
            .max()
            .unwrap_or(0)
    });
    if room < width {
        tessera_ui_test_support::test_support::test_env::exit_unrun(
            id,
            &format!("a screen at least {width} px wide"),
            &format!("the screen is {room} px wide"),
        );
    }
}
