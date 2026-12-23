// SPDX-License-Identifier: GPL-3.0-or-later
//! The colour scheme the WinUI 3 preferences windows follow. The core publishes the user's
//! choice; this module keeps the last one heard for windows opened later and maps it to the
//! requested theme of a window.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, Once, PoisonError};

use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::plugin;
use tessera_ui_tables::windows::ContrastTheme;
use windows_reactor::WindowTheme;

use crate::preferences::window;

/// The choice the core last published, as [`SchemeChoice::code`].
static CHOICE: AtomicU8 = AtomicU8::new(SchemeChoice::System.code());

/// Keeps the core listener to one registration however many times the provider opens.
static LISTENING: Once = Once::new();

/// Records the session's `choice` and forwards the core's later changes to the open windows.
pub(crate) fn install(choice: SchemeChoice) {
    CHOICE.store(choice.code(), Ordering::Relaxed);
    LISTENING.call_once(|| {
        plugin::connect_scheme_changed(|choice| {
            CHOICE.store(choice.code(), Ordering::Relaxed);
            window::request_scheme(choice);
        });
    });
}

/// The choice a window opened now starts with.
pub(crate) fn current() -> SchemeChoice {
    SchemeChoice::from_code(CHOICE.load(Ordering::Relaxed)).unwrap_or_default()
}

/// The contrast theme Windows shows, for the windows that paint on another thread.
static CONTRAST: Mutex<Option<ContrastTheme>> = Mutex::new(None);

/// Keeps the contrast theme that is on now; `None` while none is.
pub(crate) fn set_contrast(theme: Option<ContrastTheme>) {
    *CONTRAST.lock().unwrap_or_else(PoisonError::into_inner) = theme;
}

/// The contrast theme the windows paint with, if one is on.
pub(crate) fn contrast() -> Option<ContrastTheme> {
    *CONTRAST.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The requested theme of a window that follows `choice`.
pub(crate) const fn window_theme(choice: SchemeChoice) -> WindowTheme {
    match choice {
        SchemeChoice::System => WindowTheme::System,
        SchemeChoice::Light => WindowTheme::Light,
        SchemeChoice::Dark => WindowTheme::Dark,
    }
}

/// Pin only the process-local choice for a live tree inspection.
#[doc(hidden)]
pub fn notice_test_scheme(choice: SchemeChoice) -> impl Drop {
    struct Restore(u8);
    impl Drop for Restore {
        fn drop(&mut self) {
            CHOICE.store(self.0, Ordering::Relaxed);
        }
    }
    Restore(CHOICE.swap(choice.code(), Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_choice_requests_the_matching_window_theme() {
        assert_eq!(window_theme(SchemeChoice::System), WindowTheme::System);
        assert_eq!(window_theme(SchemeChoice::Light), WindowTheme::Light);
        assert_eq!(window_theme(SchemeChoice::Dark), WindowTheme::Dark);
    }

    #[test]
    fn a_new_window_starts_with_the_installed_choice() {
        install(SchemeChoice::Dark);
        assert_eq!(current(), SchemeChoice::Dark);
        install(SchemeChoice::Light);
        assert_eq!(current(), SchemeChoice::Light);
    }
}
