// SPDX-License-Identifier: GPL-3.0-or-later
//! The question before a page goes back to its defaults (`qml/QuestionPrompt.qml`), asked by the
//! foot of a settings page of the real window.

use crate::support;
use crate::support::fixtures::{KEY_ESCAPE, OpenWindow, Probe, logged_on_stderr, wait_until_still};
use tessera_ui::SectionId;

crate::support::qt_tests! {
    /// The reader sees what a restore changes before the answer: the text of the changes has the
    /// room of the question, and it stands in it.
    fn the_restore_question_shows_what_changes() {
        let open = OpenWindow::open();
        open.show(SectionId::Application);
        open.click("restore-page", "the page differs from its defaults");
        assert!(
            support::until(|| open.root.text_of("prompt-body", "visible").as_deref() == Some("true")),
            "the question never came up with its list of changes"
        );
        support::until(|| open.number("prompt-body", "width") > 0.0);
        support::settle();
        let rect = |name: &str| open.root.item_rect(name).unwrap_or_else(|| panic!("{name} is drawn"));
        let [left, top, width, height] = rect("prompt-body");
        let [box_left, box_top, box_width, box_height] = rect("prompt-background");
        assert!(width > box_width / 2.0, "the text is {width} px wide in a question of {box_width}");
        assert!(height > 0.0, "the text has no height");
        assert!(
            left >= box_left && left + width <= box_left + box_width
                && top >= box_top && top + height <= box_top + box_height,
            "the text {:?} stands outside the question {:?}",
            rect("prompt-body"),
            rect("prompt-background")
        );
    }

    /// A question about every shortcut keeps its list inside the window, where the reader scrolls it
    /// to the last line, and Escape closes it with nothing restored.
    fn a_long_restore_question_stays_in_the_window_and_closes_with_escape() {
        let open = OpenWindow::builder()
            .edit(|model| model.bindings.as_mut().expect("the keys are read").commands.clear())
            .open();
        open.show(SectionId::Shortcuts);
        open.click("restore-page", "the page differs from its defaults");
        let asked = || open.root.text_of("prompt-body", "visible").as_deref() == Some("true");
        assert!(support::until(asked), "the question never came up with its list of changes");
        wait_until_still(open.root);
        let [left, top, width, height] = open.root.item_rect("prompt-background").expect("the question is drawn");
        let (window_width, window_height) =
            (open.number("preferences", "width"), open.number("preferences", "height"));
        assert!(
            left >= 0.0 && top >= 0.0 && left + width <= window_width && top + height <= window_height,
            "the question at {left}, {top} is {width} x {height} in {window_width} x {window_height}"
        );
        let shown = open.number("prompt-body", "height");
        let whole = open.number("prompt-body", "contentHeight");
        assert!(whole > shown && shown > 0.0, "{whole} px of changes in {shown} px");

        open.root.press_key("", KEY_ESCAPE, 0, "");
        assert!(support::until(|| !asked() && !open.app().asks()), "Escape leaves the question open");
        assert!(open.sent().is_empty(), "Escape changed {:?}", open.sent());
    }

    /// The search key stays with an open question.
    fn the_search_key_does_nothing_over_the_restore_question() {
        let open = OpenWindow::open();
        open.show(SectionId::Application);
        open.click("restore-page", "the page differs from its defaults");
        assert!(
            support::until(|| open.root.text_of("prompt-body", "visible").as_deref() == Some("true")),
            "the question never came up"
        );
        assert!(open.root.emit("search-shortcut", "activated"));
        support::settle();
        assert_eq!(open.text("search", "activeFocus"), "false");
    }

    /// The buttons of the question have no symbol, and Qt has nothing to report about them.
    fn the_restore_question_opens_without_a_qml_error() {
        let open = OpenWindow::open();
        open.show(SectionId::Application);
        let (asked, logged) = logged_on_stderr(|| {
            open.click("restore-page", "the page differs from its defaults");
            support::until(|| open.root.text_of("prompt-body", "visible").as_deref() == Some("true"))
        });
        assert!(asked, "the question never came up");
        assert!(!logged.contains("TypeError"), "the question logged: {logged}");
    }
}
