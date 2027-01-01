// SPDX-License-Identifier: GPL-3.0-or-later
//! Harness helpers that name Unix types: Unix sockets, file descriptors and permissions, and
//! the live-session drivers of the Linux and macOS desktops.

pub mod ui_plugin;

#[cfg(target_os = "linux")]
pub mod gnome_live;
#[cfg(target_os = "linux")]
pub mod kwin_live;
#[cfg(target_os = "linux")]
pub mod preferences_control;
#[cfg(target_os = "linux")]
pub mod shell_control;
#[cfg(target_os = "linux")]
pub mod x11;
#[cfg(target_os = "linux")]
pub mod x11_session;

#[cfg(target_os = "macos")]
pub mod macos_ax;
#[cfg(target_os = "macos")]
pub mod macos_session;

/// GTK and libadwaita support for the smoke tests that open the real windows.
#[cfg(target_os = "linux")]
pub mod adwaita {
    pub use tessera_ui_linux_test_support::adwaita::{adwaita_look, libadwaita_or_unrun};
    pub use tessera_ui_linux_test_support::gtk::*;
}

/// The GTK main-loop helpers the widget suites wait on.
#[cfg(target_os = "linux")]
pub mod gtk_loop {
    pub use tessera_ui_linux_test_support::gtk::{
        find_widget, search_results_list, section_stack, settle, settle_for, settle_layout,
        settle_until, sidebar_rows, texts_under, wait_until,
    };
}
