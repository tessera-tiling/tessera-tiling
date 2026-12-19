// SPDX-License-Identifier: GPL-3.0-or-later
//! The accent the WinUI 3 windows paint. The core resolves the accent in force on the thread
//! that follows the system appearance and runs its accent listeners there; the windows live on
//! the WinUI shell thread. This module is the listener of that thread: it publishes the resolved
//! accent to the shell thread and asks the open window to realize again. It decides nothing.

use std::cell::Cell;

use tessera_ui::plugin;
use tessera_ui_platform_windows::publish_accent_in_force;

use crate::preferences::window;

thread_local! {
    /// Keeps the listener to one registration per following thread.
    static LISTENING: Cell<bool> = const { Cell::new(false) };
}

/// Publishes the accent in force on this thread and forwards each later refresh of the core to
/// the open window.
pub(crate) fn install() {
    publish_accent_in_force();
    if LISTENING.replace(true) {
        return;
    }
    plugin::connect_accent_changed(|_| {
        publish_accent_in_force();
        window::request_accent();
    });
}
