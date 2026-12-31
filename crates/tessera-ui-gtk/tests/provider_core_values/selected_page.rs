// SPDX-License-Identifier: GPL-3.0-or-later
//! The sidebar rows of the pages Activate and AI Agents.

use std::rc::Rc;

use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_linux_test_support::gtk::appearance::greybird_scheme;
use tessera_ui_linux_test_support::gtk::behavior::{
    assert_selected_page_at_both_scales, check_selected_pages, live,
};
use tessera_ui_test_support::test_support::test_env::require_profile;

/// Red when a second row is selected, when the symbol is not the one of the page, and when it is
/// not drawn again for a display at twice the scale.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_open_page_is_the_one_selected_row_with_a_sharp_symbol() {
    const TEST: &str = "the_open_page_is_the_one_selected_row_with_a_sharp_symbol";
    if !require_profile(TEST, &["x11", "all"]) {
        return;
    }
    assert_selected_page_at_both_scales(module_path!(), TEST, |scale| {
        live(TEST, move || {
            check_selected_pages(Rc::new(PlainLook::xfce()), greybird_scheme, scale);
        });
    });
}
