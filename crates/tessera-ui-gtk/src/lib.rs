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
fn shortcuts_panel_conforms() {
    tessera_ui_test_support::conformance::assert_guide(
        Some("gtk"),
        tessera_ui_gtk_toolkit::guide_tree,
    );
}
