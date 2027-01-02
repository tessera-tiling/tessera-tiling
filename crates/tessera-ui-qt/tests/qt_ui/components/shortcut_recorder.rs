// SPDX-License-Identifier: GPL-3.0-or-later
//! The recorder of a shortcut row of the Qt page (`qml/ShortcutsPanel.qml`) is KDE's own
//! `KeySequenceItem` (`org.kde.kquickcontrols`), not a drawn control. These tests load the page
//! for real, offscreen, start the recorder and press the keys in the window. They prove the wiring
//! (record, clear, refuse); the keyboard grab is the control's own and needs a live session. The
//! words of the name column never break in the middle.

use crate::support;
use crate::support::fixtures::{
    ALT, CONTROL, KEY_A, KEY_BACKSPACE, KEY_BACKTAB, KEY_ESCAPE, KEY_K, KEY_TAB, OpenWindow, Probe,
    SHIFT, Shortcut,
};
use tessera_ui::SectionId;
use tessera_ui::preferences::sections::{ShortcutFilter, describe_shortcuts};
use tessera_ui::preferences::{ChangeFailure, PreferencesChange};

/// The change a recording of `accelerator` sends for the first main action, the row the tests
/// record into.
fn set_shortcut(accelerator: &str) -> PreferencesChange {
    let described = describe_shortcuts(&tessera_i18n::Localizer::with_locale("en"));
    PreferencesChange::SetShortcut {
        shortcut: described.first().expect("a shortcut row").action,
        accelerator: accelerator.to_owned(),
    }
}

/// The page of the first main action over a session that cannot write the configuration.
fn writing_fails(message: &str) -> Shortcut {
    let message = message.to_owned();
    let open = OpenWindow::builder()
        .judge(move |_, _| {
            Err(ChangeFailure::NotSaved {
                message: message.clone(),
                detail: "ENOSPC".to_owned(),
            })
        })
        .open();
    open.show(SectionId::Shortcuts);
    open.choose_filter(ShortcutFilter::All);
    let described = describe_shortcuts(&tessera_i18n::Localizer::with_locale("en"));
    let key = described.first().expect("a shortcut row").key.clone();
    let command = key.strip_prefix("shortcuts.").unwrap_or(&key).to_owned();
    assert!(
        support::until(|| open
            .root
            .text_of(&format!("shortcuts-name-{command}"), "text")
            .is_some()),
        "the shortcuts page never listed {key}"
    );
    Shortcut { open, key: command }
}

/// What the shortcuts controller hands to QML.
/// The node of `tree` whose name is `name`.
fn node_named(tree: &serde_json::Value, name: &str) -> Option<serde_json::Value> {
    if tree["name"] == name {
        return Some(tree.clone());
    }
    tree["children"]
        .as_array()?
        .iter()
        .find_map(|child| node_named(child, name))
}

fn controller_data(row: &Shortcut) -> serde_json::Value {
    serde_json::from_str(&row.open.text("shortcuts-controller", "data")).expect("the page data")
}

crate::support::qt_tests! {
    /// The row records with KDE's control; the drawn recorder (Change button, key capture) is gone.
    fn the_row_records_with_the_native_key_sequence_item() {
        let row = Shortcut::new(None);
        assert_eq!(
            row.open.root.type_of(&row.part("recorder")).as_deref(),
            Some("KeySequenceItem")
        );
        for gone in ["change", "capture", "keys", "status"] {
            assert_eq!(
                row.open.root.type_of(&row.part(gone)),
                None,
                "{gone} is still drawn by the row"
            );
        }
    }

    /// A recorded combination is the change: nothing waits for a Save.
    fn a_recorded_sequence_sends_the_set_shortcut_change() {
        let row = Shortcut::new(None);
        row.record(KEY_K, CONTROL | ALT);
        assert_eq!(row.open.sent(), [set_shortcut("<Control><Alt>k")]);
    }

    /// Backspace alone clears the combination: the shortcut is disabled.
    fn backspace_sends_an_empty_shortcut() {
        let row = Shortcut::new(None);
        row.record(KEY_BACKSPACE, 0);
        assert_eq!(row.open.sent(), [set_shortcut("")]);
    }

    /// A press that is no combination (a letter alone) changes nothing: the row listens on, and
    /// after Escape the control shows what the row holds.
    fn a_sequence_that_is_no_combination_changes_nothing() {
        let row = Shortcut::new(None);
        let held = row.text("recorder", "keySequence");
        row.record(KEY_A, 0);
        assert_eq!(row.text("recorder", "recording"), "true", "the row stopped listening");
        row.open.root.press_key("", KEY_ESCAPE, 0, "");
        support::settle();
        assert!(row.open.sent().is_empty(), "no change was sent");
        assert_eq!(
            row.text("recorder", "keySequence"),
            held,
            "the control shows the combination again"
        );
    }

    /// A change the session refuses is said in the window's failure band, and the control shows
    /// the combination the session kept: the page confirms nothing it was not given.
    fn a_refused_sequence_says_why_and_the_control_shows_the_kept_combination() {
        let row = Shortcut::on(Some("that one is taken"), None);
        let held = row.text("recorder", "keySequence");
        row.record(KEY_K, CONTROL | ALT);
        assert_eq!(row.open.sent(), [set_shortcut("<Control><Alt>k")]);
        assert!(
            support::until(|| row
                .open
                .text("feedback", "text")
                .contains("that one is taken")),
            "the refusal is said: {}",
            row.open.text("feedback", "text")
        );
        assert_eq!(
            row.text("recorder", "keySequence"),
            held,
            "the control shows the combination the session kept"
        );
    }

    /// A change the session refuses is reported once, in the failure band of the window: the
    /// controller puts it in the window's notices and the page keeps it out of its rows.
    fn a_session_refusal_is_reported_once() {
        let row = Shortcut::on(Some("that one is taken"), None);
        row.record(KEY_K, CONTROL | ALT);
        assert!(
            support::until(|| row.open.text("feedback", "text").contains("that one is taken")),
            "the refusal is a notice: {}",
            row.open.text("feedback", "text")
        );
        let said = row.open.text("feedback", "text");
        assert!(said.matches("that one is taken").count() == 1, "{said}");
        // The band of the window says it; no row of the page does.
        let rows = node_named(&controller_data(&row)["tree"], "list").expect("the page has its rows");
        assert!(!rows.to_string().contains("that one is taken"));
    }

    /// A value the session could not write is the window's to say: it floats its own notice and
    /// keeps the retry.
    fn a_write_failure_is_left_to_the_window() {
        let row = writing_fails("disk full");
        row.record(KEY_K, CONTROL | ALT);
        let failed = row.open.state.text(set_shortcut("").not_saved_toast_id().as_str());
        assert!(
            support::until(|| row.open.text("toast-message", "text") == failed),
            "the window says the write failed: {}",
            row.open.text("toast-message", "text")
        );
    }

    /// A recorded combination is said to assistive technology, with the name of its command,
    /// and the focus goes back to the recorder of the row: the page states both, the controller
    /// hands them to QML.
    fn a_recorded_sequence_is_announced_and_the_focus_returns_to_the_recorder() {
        let row = Shortcut::new(None);
        row.record(KEY_K, CONTROL | ALT);
        let data = controller_data(&row);
        let said = data["heard"]["text"].as_str().unwrap_or_default();
        let name = row.text("title", "text");
        assert!(
            !name.is_empty() && said.contains(&name),
            "the command is said: {said:?}"
        );
        let focus = data["heard"]["focus"].as_str().unwrap_or_default();
        assert!(
            focus.ends_with(&format!("/list/row:{}/controls/recorder", row.key)),
            "the focus goes to the recorder: {focus:?}"
        );
        assert!(data["heard"]["seq"].as_u64().unwrap_or(0) >= 1, "the announcement is counted");
    }

    /// Tab ends a recording and goes on to Change, which comes back with the row at rest; Shift+Tab
    /// goes back. The page draws the row again then, and must not give the focus back.
    fn tab_ends_a_recording_and_moves_the_focus_on() {
        let row = Shortcut::new(None);
        let recorder = row.part("recorder");
        for (key, modifiers) in [(KEY_TAB, 0), (KEY_BACKTAB, SHIFT)] {
            assert!(row.open.root.emit(&recorder, "forceActiveFocus"));
            assert!(row.open.root.emit(&recorder, "startCapturing"));
            assert!(support::until(|| row.open.text(&recorder, "recording") == "true"));
            row.open.root.press_key("", key, modifiers, "");
            support::settle();
            assert_eq!(row.open.text(&recorder, "recording"), "false", "key {key}");
            assert_eq!(row.open.text(&recorder, "activeFocus"), "false", "key {key}");
            let on_change = row.open.text(&row.part("shortcuts-alter"), "activeFocus");
            assert_eq!(on_change == "true", key == KEY_TAB, "key {key}");
        }
        assert!(row.open.sent().is_empty(), "nothing was recorded");
    }

    /// The name column keeps the room of its longest word: a word never breaks in the middle.
    fn the_words_of_a_shortcut_name_never_break_in_the_middle() {
        let row = Shortcut::new(None);
        assert_eq!(
            row.text("title", "wrapMode"),
            "WrapAtWordBoundaryOrAnywhere",
            "the name wraps at word boundaries (`Text.Wrap`)"
        );
    }

    fn the_shortcuts_page_keeps_its_words_whole_in_portuguese_and_german() {
        for locale in ["pt-BR", "de"] {
            let open = OpenWindow::builder().locale(locale).open();
            open.show(tessera_ui::SectionId::Shortcuts);
            assert!(
                support::until(|| open
                    .root
                    .text_of("shortcuts-list", "visible")
                    .as_deref()
                    == Some("true")),
                "the page lists its commands in {locale}"
            );
        }
    }
}
