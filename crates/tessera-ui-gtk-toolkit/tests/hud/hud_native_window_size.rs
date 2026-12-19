// SPDX-License-Identifier: GPL-3.0-or-later
//! `NativeWindow` reports the size the HUD is about to have, not the size of
//! the previous announcement.
//!
//! The composition root centres the card with that size right after
//! `show` returns. GTK applies a new default size on the next layout, so the
//! mapped surface still has the previous announcement's size at that moment; a
//! card centred with it lands off-centre by half the change in width, and each
//! layout switch put it in a different place.
//!
//! Needs a display with a window manager: the `x11` live session runs `cargo test
//! -p tessera-ui-gtk --test hud hud_native_window_size:: -- --test-threads=1`.

use crate::support;
use crate::test_env;

use std::time::Duration;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudSurface, NativeWindow};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::GtkHud;

/// The size the toolkit gives the HUD once it has laid it out.
fn settled_size(hud: &GtkHud) -> (u32, u32) {
    support::pump_for(Duration::from_millis(500));
    let surface = hud.window().surface().expect("a shown HUD has a surface");
    (surface.width() as u32, surface.height() as u32)
}

fn announced(hud: &GtkHud, text: &str) -> NativeWindow {
    hud.place_within(crate::work_area());
    support::show_text(hud, text);
    HudSurface::placement(hud)
        .window()
        .expect("a shown HUD has an X11 window")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_reported_size_is_the_size_the_hud_settles_at() {
    if !test_env::require_profile("hud_native_window_size", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.hud_native_window_size");
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );

        // The text lengths of a layout cycle, short to long to short again.
        for text in [
            "Layout: Tall",
            "Layout: Middle Wide Columns",
            "Layout: Grid",
            "Layout: Three Columns on the Right",
        ] {
            let reported = announced(&hud, text);
            let settled = settled_size(&hud);
            assert_eq!(
                (reported.width, reported.height),
                settled,
                "the size reported right after showing {text:?} is not the size the HUD settles at"
            );
        }
        hud.destroy();
    });
}
