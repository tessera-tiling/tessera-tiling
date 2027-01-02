// SPDX-License-Identifier: GPL-3.0-or-later
//! The accent the WinUI 3 windows paint. The core resolves the accent in force on the thread
//! that follows the system appearance and runs its accent listeners there; the windows live on
//! the WinUI shell thread. This module is the listener of that thread: it publishes the resolved
//! accent to the shell thread and asks the open window to realize again. It decides nothing.

use std::cell::Cell;

use tessera_ui::accent::publish_accent_in_force;
use tessera_ui::plugin;
use tessera_ui_platform_windows::contrast_theme;

use crate::platform::theme;
use crate::preferences::window;

thread_local! {
    /// Keeps the listener to one registration per following thread.
    static LISTENING: Cell<bool> = const { Cell::new(false) };
}

/// Publishes what the windows paint with: the accent in force and the contrast theme.
fn publish() {
    publish_accent_in_force();
    theme::set_contrast(contrast_theme());
}

/// Publishes the accent in force on this thread and forwards each later refresh of the core to
/// the open window.
pub(crate) fn install() {
    publish();
    if LISTENING.replace(true) {
        return;
    }
    plugin::connect_accent_changed(|_| {
        publish();
        window::request_accent();
    });
}
