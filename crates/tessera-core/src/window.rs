// SPDX-License-Identifier: GPL-3.0-or-later
//! Window state rules every backend applies to the raw facts it reads: application hiding and
//! decoration restoration.
//!
//! A platform that can hide an application (macOS ⌘H) keeps its windows listed and in place
//! while they are gone from the screen. The adapter reports the raw fact; these rules decide
//! what it means.

/// A window of a hidden application is off screen, as a minimized one is.
#[must_use]
pub const fn counts_as_minimized(window_minimized: bool, app_hidden: bool) -> bool {
    window_minimized || app_hidden
}

/// A hidden application never holds the focus, although the platform may still report its key
/// window as focused for a moment.
#[must_use]
pub const fn holds_focus(app_hidden: bool, reported_focused: bool) -> bool {
    reported_focused && !app_hidden
}

/// Whether a hidden decoration is safe to restore.
pub const fn decoration_restore_needed(hidden: bool, removed_by_tessera: bool) -> bool {
    hidden && removed_by_tessera
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_app_minimizes_its_windows_and_loses_the_focus() {
        assert!(counts_as_minimized(false, true));
        assert!(counts_as_minimized(true, false));
        assert!(!counts_as_minimized(false, false));
        assert!(!holds_focus(true, true));
        assert!(holds_focus(false, true));
        assert!(!holds_focus(false, false));
    }

    #[test]
    fn restoration_is_limited_to_borders_removed_by_tessera() {
        assert!(!decoration_restore_needed(false, false));
        assert!(!decoration_restore_needed(false, true));
        assert!(!decoration_restore_needed(true, false));
        assert!(decoration_restore_needed(true, true));
    }
}
