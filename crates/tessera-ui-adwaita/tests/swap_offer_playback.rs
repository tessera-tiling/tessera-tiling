// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The offer card of the libadwaita provider under the neutral playback contract.

use tessera_ui_linux_test_support::{
    adwaita::{adwaita_look, libadwaita_or_unrun},
    gtk::swap_playback,
};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn swap_offer_card_plays_the_prepared_frames_under_libadwaita() {
    if !libadwaita_or_unrun("swap_offer_card_plays_the_prepared_frames_under_libadwaita") {
        return;
    }
    gtk4::test_synced(|| {
        let _look = adwaita_look();
        swap_playback::assert_hud_plays_swap_offer(
            "app.tesseratiling.Tessera.Test.AdwHudSwapPlayback",
            tessera_core::geometry::Rect::new(0, 0, 1280, 800).expect("a work area"),
        );
    });
}
