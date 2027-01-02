// SPDX-License-Identifier: GPL-3.0-or-later
//! Pro ends on a Pro page while a window of another application is in front: the row of Activate
//! takes the focus of the Preferences window, which stays behind.

use std::process::Command;

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use crate::x11::xdotool;
use tessera_ui::preferences::pages::nav;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui_test_support::OwnWindows;
use tessera_ui_test_support::conformance::{
    BackgroundProjection, assert_pro_withdrawal_in_background,
};
use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};

/// The process of the window that the X server names as the active one.
fn active_process() -> String {
    let active = Command::new("xdotool")
        .args(["getactivewindow", "getwindowpid"])
        .output()
        .expect("xdotool runs");
    String::from_utf8_lossy(&active.stdout).trim().to_owned()
}

crate::support::qt_tests! {
    /// It registers the Pro pages for the whole process, so `main` runs it last.
    fn pro_ends_behind_a_window_of_another_application() {
        let open = OpenWindow::builder()
            .locale("en")
            .sections(register())
            .edit(|model| {
                update(model, true);
            })
            .open();
        let offered = update(&mut open.held.borrow_mut(), true);
        let (activate, sync) = (offered[0].0, offered[1].0);
        let app = open.app();
        app.post(WindowInput::SectionPicked(sync));
        support::settle();

        let mut windows = OwnWindows::default();
        let other = windows
            .focus_witness()
            .expect("the other application starts")
            .to_string();
        assert!(
            support::until(|| active_process() == other && open.root.is_active() == Some(false)),
            "the window manager never activated the other application"
        );
        assert_pro_withdrawal_in_background(
            activate,
            sync,
            || {
                let sections = app.sections();
                let row = |object: &str, property: &str| {
                    let at = open.text(object, property).parse::<usize>().ok()?;
                    sections.get(at).copied()
                };
                BackgroundProjection {
                    section: row("preferences", "section"),
                    // Qt keeps the focus of a window that is behind in `focus`, and clears
                    // `activeFocus` until the window comes back.
                    focused: (open.text("sections", "focus") == "true")
                        .then(|| row("sections", "currentIndex").map(nav::item_id))
                        .flatten(),
                    preferences_active: open.root.is_active() == Some(true),
                    other_active: active_process() == other,
                }
            },
            || {
                update(&mut open.held.borrow_mut(), false);
                app.post(WindowInput::ModelChanged);
                support::settle();
            },
        );

        // The keyboard is on that row as soon as the reader comes back to the window.
        drop(windows);
        xdotool(&["windowactivate", "--sync", &open.root.window_id().to_string()]);
        assert!(
            support::until(|| open.text("sections", "activeFocus") == "true"),
            "the list of the pages does not take the keyboard"
        );
        assert!(open.root.set_bool("visible", false));
        support::settle();
    }
}
