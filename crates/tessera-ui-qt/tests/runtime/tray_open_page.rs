// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray's "open this page" (`TrayAction::OpenPage`) on the Qt provider: the composition root
//! asks the runtime to run the action named `preferences_page_action(section)`, and the real
//! preferences window (`qml/PreferencesWindow.qml`, loaded by the QML engine, offscreen) must
//! open, or come forward, on that page. The window is driven through `QtRuntime` itself, the
//! object the composition root holds, not through the window state the other tests build.

use super::reload::{position_of, with_runtime};
use crate::support;
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::{ActionBus, SectionId};
use tessera_ui_qt::QtRuntime;
use tessera_ui_qt::platform::shim::Root;

/// The page the open window shows, as the index the QML `section` property holds.
fn shown_section(window: Root) -> i32 {
    window
        .text_of("preferences", "section")
        .and_then(|text| text.parse().ok())
        .expect("the window exposes its section")
}

/// Runs the tray's action for `section` and returns the window it left open.
fn open_page(section: SectionId) -> Root {
    with_runtime(|runtime| runtime.activate_action(&preferences_page_action(section)));
    support::settle();
    with_runtime(QtRuntime::preferences_window)
        .unwrap_or_else(|| panic!("{section:?}: the action opened no window"))
}

crate::support::qt_tests! {
    fn tray_integration_install_opens_the_existing_consent() {
        use super::reload::{restore_integration, with_missing_integration};
        use tessera_ui::preferences::window_controller::WindowInput;
        use tessera_ui_qt::platform::bridge;

        let previous = with_missing_integration();
        with_runtime(|runtime| {
            assert!(runtime.has_action(tessera_ui::ASK_INTEGRATION_INSTALL_ACTION));
            runtime.activate_action(tessera_ui::ASK_INTEGRATION_INSTALL_ACTION);
        });
        support::settle();
        let app = bridge::app().expect("the action opened Preferences");
        assert!(app.controller().question().is_some(), "the action opened consent");
        app.post(WindowInput::Escape);
        support::settle();
        assert!(app.controller().question().is_none());
        restore_integration(previous);
    }

    fn the_page_action_of_every_section_is_registered() {
        with_runtime(|runtime| {
            for section in SectionId::all().iter().copied() {
                assert!(
                    runtime.has_action(&preferences_page_action(section)),
                    "the runtime has no action for {section:?}"
                );
            }
            assert!(runtime.has_action(tessera_ui::PREFERENCES_ACTION));
        });
    }

    fn running_a_page_action_opens_the_window_on_that_page() {
        let window = open_page(SectionId::About);
        assert_eq!(
            window.text_of("preferences", "visible").as_deref(),
            Some("true"),
            "the window is not shown"
        );
        assert_eq!(
            shown_section(window),
            position_of(SectionId::About),
            "the window opened on another page"
        );
    }

    fn a_second_page_action_brings_the_same_window_forward_on_the_new_page() {
        let first = open_page(SectionId::About);
        for section in [SectionId::About, SectionId::Rules, SectionId::About] {
            let window = open_page(section);
            assert_eq!(
                window, first,
                "{section:?}: a second window opened instead of the first coming forward"
            );
            assert_eq!(
                shown_section(window),
                position_of(section),
                "{section:?}: the window stayed on another page"
            );
        }
    }

    /// A request for the page on the screen leaves it where the reader scrolled it to.
    fn a_page_action_for_the_open_page_keeps_its_place() {
        let window = open_page(SectionId::Application);
        let number = |property: &str| -> f64 {
            window
                .text_of("settings-scroller", property)
                .and_then(|text| text.parse().ok())
                .unwrap_or_else(|| panic!("the page has no {property}"))
        };
        assert!(window.set_text("preferences", "height", "420"));
        support::settle();
        let bottom = number("contentHeight") - number("height");
        assert!(bottom > 0.0, "the page is taller than the window");
        assert!(window.set_text("settings-scroller", "contentY", &bottom.to_string()));
        support::settle();
        let place = number("contentY");
        assert!(place > number("originY"));

        open_page(SectionId::Application);
        assert_eq!(number("contentY"), place, "the request scrolled the page");

        open_page(SectionId::Mouse);
        assert_eq!(number("contentY"), number("originY"), "another page starts at its top");
    }

    /// The tray's "Restore layouts…": the window opens on About with the confirmation, from any
    /// page, and cancelling it closes the question.
    fn the_reset_layouts_action_opens_about_with_the_confirmation() {
        with_runtime(|runtime| {
            assert!(runtime.has_action(tessera_ui::RESET_LAYOUTS_ACTION));
        });
        open_page(SectionId::Rules);
        with_runtime(|runtime| runtime.activate_action(tessera_ui::RESET_LAYOUTS_ACTION));
        support::settle();
        let window =
            with_runtime(QtRuntime::preferences_window).expect("the action opened no window");
        assert_eq!(shown_section(window), position_of(SectionId::About));
        let asked = || window.text_of("panel", "resetAsked");
        assert!(
            support::until(|| asked().as_deref() == Some("true")),
            "the action did not ask before restoring"
        );
        assert!(window.emit("diag-reset-cancel", "triggered"));
        support::settle();
        assert_eq!(asked().as_deref(), Some("false"));
    }
}
