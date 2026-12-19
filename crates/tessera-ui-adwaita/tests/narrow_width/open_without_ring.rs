// SPDX-License-Identifier: GPL-3.0-or-later
//! A preferences window opened without the keyboard draws no focus ring, as in the prototype:
//! the focus is on the navigation, but GTK shows the ring only once a key is used.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test narrow_width -- --test-threads=1 open_without_ring::`.

use gtk4::prelude::*;

use crate::fixture::open_at;
use crate::support::{self, DISPLAY_PROFILES};
use crate::test_env;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_opened_by_the_launcher_shows_no_focus_ring() {
    if !test_env::require_profile("open_without_ring", DISPLAY_PROFILES) {
        return;
    }
    if !support::libadwaita_or_unrun("a_window_opened_by_the_launcher_shows_no_focus_ring") {
        return;
    }
    crate::support::synced(|| {
        let opened = open_at("OpenNoRing", "en", 960, 780);
        support::settle_for(60, std::time::Duration::from_millis(10));
        assert!(
            !opened.window.gets_focus_visible(),
            "the window opens with the ring hidden"
        );
        opened.window.destroy();
    });
}
