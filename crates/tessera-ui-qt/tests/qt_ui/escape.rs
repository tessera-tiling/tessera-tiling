// SPDX-License-Identifier: GPL-3.0-or-later
//! Escape in the search field of the sidebar is the core's to answer
//! (`NavigationSearch::on_escape`): a typed query is cleared, and with nothing typed the Escape
//! goes on and the window closes.

use crate::support;
use crate::support::fixtures::{KEY_ESCAPE, OpenWindow, Probe};

crate::support::qt_tests! {
    /// The first Escape empties the field and keeps the window; the next, with nothing typed,
    /// closes the window.
    fn escape_in_the_sidebar_search_clears_it_then_closes_the_window() {
        let open = OpenWindow::open();
        assert!(open.root.set_text("search", "text", "zzz"));
        assert!(open.root.emit("search", "forceActiveFocus"));
        support::settle();
        assert!(open.root.press_key("", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("search", "text").is_empty()),
            "Escape kept the query"
        );
        assert_eq!(open.text("preferences", "visible"), "true", "Escape closed the window with a query typed");

        assert!(open.root.press_key("", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("preferences", "visible") == "false"),
            "with nothing typed Escape did not close the window"
        );
    }

    /// A whitespace-only query shows no popup, keeps the shortcut hint visible, clears on the
    /// first Escape without closing the window, and closes on the second Escape.
    fn escape_with_whitespace_query_clears_field_and_keeps_window_open() {
        let open = OpenWindow::open();
        assert!(open.root.set_text("search", "text", "   "));
        assert!(open.root.emit("search", "forceActiveFocus"));
        support::settle();
        assert_eq!(open.text("search-hint", "visible"), "true");
        assert_eq!(open.text("search-popup", "visible"), "false");

        assert!(open.root.press_key("", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("search", "text").is_empty()),
            "Escape kept the whitespace query"
        );
        assert_eq!(open.text("preferences", "visible"), "true");
        assert_eq!(open.text("search-hint", "visible"), "true");

        assert!(open.root.press_key("", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("preferences", "visible") == "false"),
            "second Escape did not close the window"
        );
    }

    /// Escape clears active search results, updates `searching`, and keeps the shortcut hint
    /// visible.
    fn escape_clears_results_and_keeps_hint_visible() {
        let open = OpenWindow::open();
        assert!(open.root.set_text("search", "text", "layout"));
        assert!(open.root.emit("search", "forceActiveFocus"));
        support::settle();
        assert_eq!(open.text("sidebar", "searching"), "true");
        assert_eq!(open.text("search-hint", "visible"), "true");
        assert_eq!(open.text("search-popup", "visible"), "true");

        assert!(open.root.press_key("", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("search", "text").is_empty()),
            "Escape did not clear the search field"
        );
        support::settle();
        assert_eq!(open.text("sidebar", "searching"), "false");
        assert_eq!(open.text("search-hint", "visible"), "true");
        assert_eq!(open.text("search-popup", "visible"), "false");
        assert_eq!(open.text("preferences", "visible"), "true");
    }
}
