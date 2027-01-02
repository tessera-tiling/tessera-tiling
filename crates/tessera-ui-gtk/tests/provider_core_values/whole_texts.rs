// SPDX-License-Identifier: GPL-3.0-or-later
//! The texts of every page in the ten languages.

use std::rc::Rc;

use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};
use tessera_ui_linux_test_support::gtk::behavior::{
    assert_whole_texts, assert_wrapped_parts, live,
};
use tessera_ui_test_support::conformance::SWEPT_WIDTHS;

/// Red when a text or a page name is shortened, when a page is wider than its room, when a chord
/// breaks between its keys, when the places of a layout stay on one line, and when the link of the
/// drag modifier stands over its keys.
fn check(test: &'static str, width: u32) {
    live(test, move || {
        let look: Rc<dyn GtkLook> = Rc::new(PlainLook::xfce());
        assert_whole_texts(&look, width);
        assert_wrapped_parts(&look, width);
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
