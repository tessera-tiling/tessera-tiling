// SPDX-License-Identifier: GPL-3.0-or-later
//! Probe of the HUD under libadwaita: its card has a content size and the window an accessible
//! name. Kept apart from the look parity checks, which compare pixels and structure.

use crate::support;

use std::time::Duration;

use gtk4::prelude::*;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_hud_has_a_content_size_and_an_accessible_name() {
    if !support::libadwaita_or_unrun("the_adwaita_hud_has_a_content_size_and_an_accessible_name") {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let _adw_look = support::adwaita_look();
        let app = support::application("app.tesseratiling.Tessera.Test.HudProbe");
        let drawn = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT;
        let hud = tessera_ui_gtk_toolkit::GtkHud::with_options(
            &app,
            drawn,
            Duration::from_secs(60),
            &support::en_localizer(),
        );
        tessera_ui::HudSurface::place_within(
            &hud,
            tessera_core::geometry::Rect::new(0, 0, 3840, 2000).expect("a work area"),
        );
        support::show_text(&hud, "Tall");
        assert!(
            support::wait_until_within(Duration::from_secs(5), || {
                hud.window().is_mapped() && hud.window().width() > 0 && hud.window().height() > 0
            }),
            "the HUD is mapped with a content size"
        );
        let window = hud.window();
        assert!(
            window.width() > 0 && window.height() > 0,
            "the HUD content size is {}x{}",
            window.width(),
            window.height()
        );
        let name = window
            .title()
            .map(|title| title.to_string())
            .unwrap_or_default();
        assert!(
            !name.trim().is_empty() && !name.contains("hud-window-title"),
            "the HUD has an accessible name, got {name:?}"
        );
        hud.destroy();
    })
}
