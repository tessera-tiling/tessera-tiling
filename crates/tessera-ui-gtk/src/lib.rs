// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! The plain GTK 4 provider of Tessera's UI: [`GtkProvider`] draws the
//! windows with the desktop's GTK theme through the shared
//! `tessera-ui-gtk-toolkit` crate. The libadwaita provider lives in
//! `tessera-ui-adwaita`; neither depends on the other.

#![forbid(unsafe_code)]

mod provider;

pub use provider::GtkProvider;

#[cfg(test)]
#[test]
#[ignore = "requires a private GTK display and session bus"]
fn shortcuts_panel_reads_widgets() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route(); // The installed Tessera may hold the id of the application on the bus of the desktop.
    tessera_ui_test_support::test_support::test_env::private_session_bus(
        "shortcuts_panel_reads_widgets",
    );
    gtk4::init().unwrap();
    let look = tessera_ui_gtk_toolkit::preferences::PlainLook::xfce();
    let runtime = tessera_ui_gtk_toolkit::GtkRuntimeAdapter::new(std::rc::Rc::new(look));
    tessera_ui_linux_test_support::gtk::guide::check(runtime, "gtk");
}
