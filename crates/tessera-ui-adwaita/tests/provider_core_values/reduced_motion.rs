// SPDX-License-Identifier: GPL-3.0-or-later
//! The reduced motion setting, read again when it changes.

use tessera_i18n::Localizer;
use tessera_ui_linux_test_support::adwaita::{adwaita_look, libadwaita_or_unrun};
use tessera_ui_linux_test_support::gtk::application;
use tessera_ui_linux_test_support::gtk::behavior::{
    LiveHud, assert_card_without_motion, assert_pictures_without_motion, live,
};

/// Red when the card fades in with the motion off, when it reads the setting only at the start,
/// and when its first frame lacks a part.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_card_is_complete_in_its_first_frame_without_motion() {
    const TEST: &str = "the_card_is_complete_in_its_first_frame_without_motion";
    live(TEST, || {
        if !libadwaita_or_unrun(TEST) {
            return;
        }
        let app = application("app.tesseratiling.test.adw_reduced_motion");
        let words = Localizer::with_locale("en");
        assert_card_without_motion(TEST, &LiveHud::new(&app, &words), &words);
    });
}

/// Red when a picture still moves after the setting changed under the open page.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_layout_pictures_stand_still_without_motion() {
    const TEST: &str = "the_layout_pictures_stand_still_without_motion";
    live(TEST, || {
        if libadwaita_or_unrun(TEST) {
            assert_pictures_without_motion(adwaita_look());
        }
    });
}
