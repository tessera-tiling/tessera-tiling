// SPDX-License-Identifier: GPL-3.0-or-later
//! The GNOME HUD card draws what the core declares: the thumbnail at `HUD_CARD`'s size
//! with the icon of Tessera, a title and a detail line, in the light scheme as in the dark one.
//! Needs a display: the `x11` live session runs `cargo test -p tessera-ui-gtk --test hud hud_card_gnome::`.

use crate::{support, test_env};

use std::time::Duration;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HUD_CARD, HudSurface};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::GtkHud;

fn descendants(widget: &gtk4::Widget, into: &mut Vec<gtk4::Widget>) {
    let mut child = widget.first_child();
    while let Some(current) = child {
        // GTK hangs a tooltip window on every toplevel the pointer reaches (the virtual display
        // centres its pointer over the centred card): it is no part of what the card draws.
        if current.type_().name() == "GtkTooltipWindow" {
            child = current.next_sibling();
            continue;
        }
        descendants(&current, into);
        child = current.next_sibling();
        into.push(current);
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_card_draws_what_the_core_declares_in_both_schemes() {
    if !test_env::require_profile("hud_card_gnome", &["x11", "gnome-wayland", "all"]) {
        return;
    }
    support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let only = std::env::var("TESSERA_HUD_SCHEME").ok();
        for dark in [false, true] {
            if only
                .as_deref()
                .is_some_and(|scheme| scheme != if dark { "dark" } else { "light" })
            {
                continue;
            }
            gtk4::Settings::default()
                .expect("settings")
                .set_gtk_application_prefer_dark_theme(dark);
            let app = support::application(format!("app.tesseratiling.test.hud_card_gnome.{dark}"));
            let hud = GtkHud::with_options(
                &app,
                DrawnValues::DEFAULT,
                Duration::from_secs(60),
                &Localizer::with_locale("en"),
            );
            hud.place_within(tessera_core::geometry::Rect::new(0, 0, 3840, 2000).expect("area"));
            support::show_card(&hud, LayoutId::Tall, "Work");
            support::pump_for(Duration::from_millis(500));

            let mut all = Vec::new();
            descendants(hud.window().upcast_ref(), &mut all);
            let icons: Vec<_> = all
                .iter()
                .filter_map(|w| w.downcast_ref::<gtk4::Image>())
                .map(gtk4::Image::pixel_size)
                .collect();
            assert_eq!(icons, [HUD_CARD.thumbnail_mark as i32], "dark={dark}");
            let thumbnail = all
                .iter()
                .find(|w| w.is::<gtk4::DrawingArea>())
                .expect("a thumbnail");
            assert_eq!(
                (thumbnail.width(), thumbnail.height()),
                (
                    HUD_CARD.thumbnail_width as i32,
                    HUD_CARD.thumbnail_height() as i32
                ),
                "dark={dark}"
            );
            let _title = all
                .iter()
                .find(|w| w.has_css_class("tessera-hud-title"))
                .expect("title");
            let detail = all
                .iter()
                .find(|w| w.has_css_class("tessera-hud-detail"))
                .expect("detail line");
            assert!(detail.height() > 0, "dark={dark}: the detail line is drawn");
            // A capture run keeps the card on screen while the VM shoots it.
            if let Some(secs) = std::env::var("TESSERA_HUD_HOLD_SECS")
                .ok()
                .and_then(|v| v.parse().ok())
            {
                support::pump_for(Duration::from_secs(secs));
            }
            hud.destroy();
        }
    });
}
