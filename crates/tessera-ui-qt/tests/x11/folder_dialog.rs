// SPDX-License-Identifier: GPL-3.0-or-later
//! The folder dialog of a contributed page, with real keys (`xdotool`): the button opens it,
//! Escape cancels it and its own button takes the folder it selects. Each answer returns the
//! keyboard to the button, and only a chosen folder reaches the session.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use crate::x11::xdotool;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
use tessera_ui_test_support::test_support::extension::{
    fake_folder_change, fake_folder_id, fake_page_id,
};

fn press(keys: &[&str]) {
    xdotool(&[&["key", "--clearmodifiers"][..], keys].concat());
}

crate::support::qt_tests! {
    /// It registers the Pro pages for the whole process, as `pro_background` does.
    fn the_keyboard_cancels_the_folder_dialog_and_then_chooses_a_folder() {
        // Qt's dialog starts in the working directory and selects the first folder in it.
        let parent = tempfile::tempdir().expect("a temporary folder");
        let chosen = parent.path().canonicalize().expect("its real path").join("chosen");
        std::fs::create_dir(&chosen).expect("the folder to choose");
        let before = std::env::current_dir().expect("a working directory");
        std::env::set_current_dir(parent.path()).expect("the temporary folder opens");

        let open = OpenWindow::builder()
            .locale("en")
            .sections(register())
            .edit(|model| {
                update(model, true);
            })
            .open();
        let sync = update(&mut open.held.borrow_mut(), true)[1].0;
        let app = open.app();
        app.post(WindowInput::SectionPicked(sync));
        support::settle();
        let content = NodeId::root(Surface::Preferences).child("window").child("content");
        let button = fake_folder_id(&fake_page_id(&content)).to_string();
        xdotool(&["windowactivate", "--sync", &open.root.window_id().to_string()]);
        assert!(open.root.emit(&button, "forceActiveFocus"), "no {button}");
        let focused = || open.text(&button, "activeFocus") == "true";
        assert!(support::until(focused), "the button never took the keyboard");
        let sent = open.sent();

        // Opens the dialog, answers it with `keys` and says whether the button has the keyboard
        // again.
        let answer = |keys: &[&str]| {
            let heard = app.heard().seq;
            press(&["space"]);
            assert!(support::until(|| !focused()), "the folder dialog never took the keyboard");
            support::settle();
            press(keys);
            support::until(|| app.heard().seq > heard && focused())
        };

        assert!(answer(&["Escape"]), "the button has no focus after Escape");
        assert_eq!(open.sent(), sent, "a cancelled dialog changes nothing");

        // The theme decides the order of the two buttons: a press on Cancel closes the dialog and
        // the next round goes one button further.
        let change = fake_folder_change(chosen.to_str().expect("a UTF-8 path"));
        let picked = (1..=3).any(|tabs| {
            let mut keys = vec!["Tab"; tabs];
            keys.push("space");
            if !answer(&keys) {
                assert!(!open.sent().contains(&change), "the choice did not return the keyboard");
                press(&["Escape"]);
                assert!(support::until(focused), "the folder dialog stays open");
            }
            open.sent().contains(&change)
        });
        assert!(picked, "no button of the dialog chose {}: {:?}", chosen.display(), open.sent());
        assert!(focused(), "the button has no focus after the choice");

        std::env::set_current_dir(before).expect("the first working directory");
        assert!(open.root.set_bool("visible", false));
        support::settle();
    }
}
