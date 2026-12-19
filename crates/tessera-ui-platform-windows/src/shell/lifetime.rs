// SPDX-License-Identifier: GPL-3.0-or-later
//! What keeps the WinUI run alive once its last window is closed.
//!
//! The reactor ends `run_component` when its last window closes, and `run_application` when it
//! has no windows, no pending shows, no services and no notification icons. A window the user
//! closes must therefore either stay alive (hidden) or leave something else holding the run.
//! This module names that holder, the [`Anchor`], and says what a close request means for it.
//! It is pure, so every host tests it; only the window procedure and the tray cutover touch it.

use std::sync::atomic::{AtomicU8, Ordering};

/// What holds the WinUI run up while no window is visible.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Anchor {
    /// The preferences window itself: the close box hides it and never destroys it, so the run
    /// keeps its one window. This is the anchor while the legacy Win32 tray owns the
    /// notification icon, because the reactor offers no keep-alive of its own.
    HiddenWindow,
    /// A reactor-owned `NotifyIcon` declared in the application view: the run lives as long as
    /// the icon does, so a closed window may be destroyed and shown again with `show_window`.
    /// The tray cutover sets this anchor when the reactor takes over the icon.
    ReactorTray,
}

/// What the window does with a close request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Close {
    /// Hide the window and keep it for the next show.
    Hide,
    /// Let the window be destroyed; something else holds the run.
    Destroy,
}

impl Anchor {
    /// What a close request means while this anchor holds the run.
    #[must_use]
    pub const fn on_close(self) -> Close {
        match self {
            Self::HiddenWindow => Close::Hide,
            Self::ReactorTray => Close::Destroy,
        }
    }

    const fn code(self) -> u8 {
        match self {
            Self::HiddenWindow => 0,
            Self::ReactorTray => 1,
        }
    }

    const fn from_code(code: u8) -> Self {
        match code {
            1 => Self::ReactorTray,
            _ => Self::HiddenWindow,
        }
    }
}

static ANCHOR: AtomicU8 = AtomicU8::new(Anchor::HiddenWindow.code());

/// The anchor holding the run now.
#[must_use]
pub fn current() -> Anchor {
    Anchor::from_code(ANCHOR.load(Ordering::SeqCst))
}

/// Replaces the anchor. The tray cutover calls this once the reactor owns the notification icon.
pub fn set(anchor: Anchor) {
    ANCHOR.store(anchor.code(), Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::{Anchor, Close, current, set};

    #[test]
    fn a_hidden_window_hides_on_close_and_a_reactor_tray_lets_it_go() {
        assert_eq!(Anchor::HiddenWindow.on_close(), Close::Hide);
        assert_eq!(Anchor::ReactorTray.on_close(), Close::Destroy);
    }

    #[test]
    fn the_run_starts_anchored_to_its_hidden_window_and_the_anchor_can_move() {
        assert_eq!(current(), Anchor::HiddenWindow);
        set(Anchor::ReactorTray);
        assert_eq!(current(), Anchor::ReactorTray);
        set(Anchor::HiddenWindow);
        assert_eq!(current(), Anchor::HiddenWindow);
    }
}
