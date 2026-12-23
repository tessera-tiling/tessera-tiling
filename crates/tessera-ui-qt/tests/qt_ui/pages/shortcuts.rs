// SPDX-License-Identifier: GPL-3.0-or-later
//! The recorder of a shortcut row tells the page when it starts and stops listening
//! (`Edit::Toggle` on its node); Escape is then the page's to answer, never the control's. KDE's
//! recorder listens for as long as the page says that the row records, and no longer.

use crate::support;
use crate::support::fixtures::{KEY_ESCAPE, Probe, Shortcut};
use tessera_ui::preferences::sections::describe_shortcuts;

/// Starts the recorder of the row of `command`, as Change does.
fn start(row: &Shortcut, command: &str) -> String {
    let recorder = format!("shortcuts-recorder-{command}");
    row.open.click(
        &format!("shortcuts-alter-{command}"),
        "the row can be changed",
    );
    assert!(
        support::until(|| row.open.text(&recorder, "recording") == "true"),
        "{command} never started recording"
    );
    support::settle();
    recorder
}

/// Presses Ctrl+Alt+K in the window.
fn press_a_combination(row: &Shortcut) {
    row.open.root.press_key("", 0x4b, 0x0c00_0000, "k");
    support::settle();
}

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

    /// After Cancel no key can replace the shortcut: KDE's recorder stops with the row.
    fn cancel_stops_the_recorder_and_keeps_the_shortcut() {
        let row = Shortcut::new(None);
        let held = row.text("recorder", "keySequence");
        let recorder = start(&row, &row.key);
        row.open.click(&format!("shortcuts-cancel-{}", row.key), "a recording can be cancelled");
        support::settle();
        assert_eq!(row.open.text(&recorder, "recording"), "false", "KDE still records");
        press_a_combination(&row);
        assert!(row.open.sent().is_empty(), "a cancelled recording sent {:?}", row.open.sent());
        assert_eq!(row.text("recorder", "keySequence"), held);
    }

    /// One row records at a time: Change on another row ends the first recording.
    fn a_second_recording_stops_the_first() {
        let row = Shortcut::new(None);
        let described = describe_shortcuts(&tessera_i18n::Localizer::with_locale("en"));
        let second = described
            .iter()
            .map(|shortcut| shortcut.key.strip_prefix("shortcuts.").unwrap_or(&shortcut.key))
            .find(|key| *key != row.key)
            .expect("a second command");
        let first = start(&row, &row.key);
        let next = start(&row, second);
        assert_eq!(row.open.text(&first, "recording"), "false", "both rows record");
        assert_eq!(row.open.text(&next, "recording"), "true", "the second row stopped too");
        press_a_combination(&row);
        let sent = row.open.sent();
        assert_eq!(sent.len(), 1, "one row takes the keys: {sent:?}");
        assert_eq!(row.open.text(&next, "recording"), "false");
    }
}
