// SPDX-License-Identifier: GPL-3.0-or-later
//! The texts of every page in the ten languages.

use tessera_ui_linux_test_support::adwaita::{adwaita_look, libadwaita_or_unrun};
use tessera_ui_linux_test_support::gtk::behavior::{assert_whole_texts, live};
use tessera_ui_test_support::conformance::SWEPT_WIDTHS;

/// Red when a text or a page name is shortened, when a page is wider than its room, and when a
/// chord breaks between its keys.
fn check(test: &'static str, width: u32) {
    live(test, move || {
        if libadwaita_or_unrun(test) {
            assert_whole_texts(&adwaita_look(), width);
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_text_is_whole_in_a_narrow_window() {
    check("every_text_is_whole_in_a_narrow_window", SWEPT_WIDTHS[0]);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_text_is_whole_in_a_wide_window() {
    check("every_text_is_whole_in_a_wide_window", SWEPT_WIDTHS[1]);
}
