// SPDX-License-Identifier: GPL-3.0-or-later
//! The buttons of a notice under a real pointer.

use tessera_i18n::Localizer;
use tessera_ui_linux_test_support::adwaita::libadwaita_or_unrun;
use tessera_ui_linux_test_support::gtk::application;
use tessera_ui_linux_test_support::gtk::behavior::{LiveHud, assert_notice_click, live};
use tessera_ui_tables::adwaita::Libadwaita;
use tessera_ui_test_support::test_support::test_env::require_profile;

/// Red when a click does not run the action of the button once, and when the card takes the focus
/// from the window the person works in.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_click_on_a_notice_button_leaves_the_focus_in_the_other_window() {
    const TEST: &str = "a_click_on_a_notice_button_leaves_the_focus_in_the_other_window";
    if !require_profile(TEST, &["x11", "all"]) {
        return;
    }
    live(TEST, || {
        if !libadwaita_or_unrun(TEST) {
            return;
        }
        let app = application("app.tesseratiling.test.adw_notice_click");
        let hud = LiveHud::new(&app, &Localizer::with_locale("en"));
        assert_notice_click(TEST, &hud, &Libadwaita);
    });
}
