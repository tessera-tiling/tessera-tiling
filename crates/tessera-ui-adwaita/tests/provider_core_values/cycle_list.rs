// SPDX-License-Identifier: GPL-3.0-or-later
//! What the list of the layout cycle paints.

use tessera_ui_linux_test_support::adwaita::{adwaita_look, adwaita_scheme, libadwaita_or_unrun};
use tessera_ui_linux_test_support::gtk::behavior::{
    assert_cycle_row_ring, assert_one_cycle_border, live,
};
use tessera_ui_test_support::test_support::test_env::require_profile;

/// The profiles with a real pointer under a window manager.
const POINTER: &[&str] = &["x11", "all"];

/// A row shows its focus ring after a key and never after a click, on all four sides.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_ring_of_a_cycle_row_is_whole_and_only_the_keyboard_shows_it() {
    const TEST: &str = "the_ring_of_a_cycle_row_is_whole_and_only_the_keyboard_shows_it";
    if !require_profile(TEST, POINTER) {
        return;
    }
    live(TEST, || {
        if libadwaita_or_unrun(TEST) {
            assert_cycle_row_ring(adwaita_look(), adwaita_scheme);
        }
    });
}

/// The list has the one round border of a card, and no square one around it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_cycle_list_has_one_round_border() {
    const TEST: &str = "the_cycle_list_has_one_round_border";
    live(TEST, || {
        if libadwaita_or_unrun(TEST) {
            assert_one_cycle_border(adwaita_look(), adwaita_scheme);
        }
    });
}
