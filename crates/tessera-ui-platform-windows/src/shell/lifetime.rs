// SPDX-License-Identifier: GPL-3.0-or-later
//! What keeps the WinUI run alive once its last window is closed.
//!
//! The reactor ends `run_component` when its last window closes, and `run_application` when it
//! has no windows, no pending shows, no services and no notification icons. A window the user
//! closes must therefore either stay alive (hidden) or leave something else holding the run.
//! Store the reactor fact so both native close handlers can read the neutral policy.

use std::sync::atomic::{AtomicBool, Ordering};
use tessera_ui::preferences::window_actions::WindowAnchor;

static REACTOR_TRAY: AtomicBool = AtomicBool::new(false);

/// The anchor holding the run now.
#[must_use]
pub fn current() -> WindowAnchor {
    WindowAnchor::for_reactor_tray(REACTOR_TRAY.load(Ordering::SeqCst))
}

/// Replaces the anchor. The tray cutover calls this once the reactor owns the notification icon.
pub fn set(reactor_tray: bool) {
    REACTOR_TRAY.store(reactor_tray, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::{WindowAnchor, current, set};

    #[test]
    fn the_run_starts_anchored_to_its_hidden_window_and_the_anchor_can_move() {
        assert_eq!(current(), WindowAnchor::HiddenWindow);
        set(true);
        assert_eq!(current(), WindowAnchor::ReactorTray);
        set(false);
        assert_eq!(current(), WindowAnchor::HiddenWindow);
    }
}
