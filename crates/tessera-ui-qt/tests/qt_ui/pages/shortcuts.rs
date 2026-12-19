// SPDX-License-Identifier: GPL-3.0-or-later
//! The recorder of a shortcut row tells the page when it starts and stops listening
//! (`Edit::Toggle` on its node); Escape is then the page's to answer, never the control's.

use crate::support;
use crate::support::fixtures::{KEY_ESCAPE, Probe, Shortcut};

crate::support::qt_tests! {
    /// Escape while a recorder listens stops it and keeps the window; the next Escape, with
    /// nothing left to drop, closes the window.
    fn escape_while_a_recorder_listens_is_answered_by_the_page() {
        let row = Shortcut::new(None);
        let recorder = row.part("recorder");
        assert!(row.open.root.emit(&recorder, "startCapturing"));
        support::settle();
        assert!(row.open.root.press_key("", KEY_ESCAPE, 0, ""));
        support::settle();
        assert_eq!(row.open.text("preferences", "visible"), "true", "the first Escape closed the window");
        assert!(row.open.root.press_key("", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| row.open.text("preferences", "visible") == "false"),
            "the Escape after the recording did not close the window"
        );
    }
}
