// SPDX-License-Identifier: GPL-3.0-or-later

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn swap_offer_card_plays_the_prepared_frames() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        tessera_ui_linux_test_support::gtk::swap_playback::assert_hud_plays_swap_offer(
            "app.tesseratiling.Tessera.Test.HudSwapPlayback",
            crate::work_area(),
        );
    });
}
