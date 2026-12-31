// SPDX-License-Identifier: GPL-3.0-or-later
//! The sidebar rows of the pages Activate and AI Agents.

use tessera_ui_linux_test_support::adwaita::{adwaita_look, adwaita_scheme, libadwaita_or_unrun};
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
            if libadwaita_or_unrun(TEST) {
                check_selected_pages(adwaita_look(), adwaita_scheme, scale);
            }
        });
    });
}
