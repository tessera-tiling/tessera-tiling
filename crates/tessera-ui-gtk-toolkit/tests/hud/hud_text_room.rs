// SPDX-License-Identifier: GPL-3.0-or-later
//! The core says how much room the HUD text has (`tessera_ui::hud::fit_card`); the GTK card
//! measures against it, so a long line wraps and the window stays inside the work area instead
//! of growing with the text.
//!
//! Needs a display with a window manager: the `x11` live session runs `cargo test -p
//! tessera-ui-gtk --test hud hud_text_room:: -- --test-threads=1`.

use crate::support;
use crate::test_env;

use std::time::Duration;

use gtk4::prelude::*;
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HUD_CARD, HudSurface, fit_card};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::GtkHud;

const LONG: &str = "Window placement was rejected because the requested geometry does not fit \
                    on this output, so the application keeps the size it already has";

fn area(width: u32) -> Rect {
    Rect::new(0, 0, width, 900).expect("a work area")
}

fn hud(name: &str) -> GtkHud {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!("app.tesseratiling.test.hud_text_room.{name}"));
    GtkHud::with_options(
        &app,
        DrawnValues::DEFAULT,
        Duration::from_secs(60),
        &Localizer::with_locale("en"),
    )
}

/// The card's size in logical pixels once the HUD settled: what the toolkit gave the surface.
fn settled(hud: &GtkHud) -> (u32, u32) {
    support::pump_for(Duration::from_millis(500));
    let surface = hud.window().surface().expect("a shown HUD has a surface");
    let scale = surface.scale_factor();
    (
        (surface.width() / scale) as u32,
        (surface.height() / scale) as u32,
    )
}

/// The widest a card may be: the text room the core gives, and the chrome around it.
fn widest(work: Rect, thumbnail: bool) -> u32 {
    let beside = if thumbnail {
        HUD_CARD.thumbnail_width + HUD_CARD.spacing
    } else {
        HUD_CARD.mark + HUD_CARD.spacing
    };
    fit_card(&HUD_CARD, work, thumbnail, None).text_room
        + HUD_CARD.padding_left
        + HUD_CARD.padding_right
        + beside
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_long_line_wraps_inside_the_text_room_of_a_narrow_work_area() {
    if !test_env::require_profile("hud_text_room", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        let narrow = area(360);
        let hud = hud("wraps");
        hud.place_within(narrow);
        support::show_text(&hud, LONG);
        let (width, height) = settled(&hud);

        assert!(
            width <= widest(narrow, false),
            "the card is {width}px wide, the core leaves {}px",
            widest(narrow, false)
        );
        let label = support::hud_label(&hud);
        let one_line = label.measure(gtk4::Orientation::Vertical, -1).1;
        assert!(
            label.height() >= 2 * one_line,
            "the text did not wrap: card {width}x{height}, label {}px high, one line {one_line}px",
            label.height()
        );
        hud.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_same_line_stays_on_one_line_where_the_work_area_has_room() {
    if !test_env::require_profile("hud_text_room", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        let hud = hud("wide");
        hud.place_within(area(3840));
        support::show_text(&hud, LONG);
        let (width, _) = settled(&hud);
        let label = support::hud_label(&hud);

        assert!(width > widest(area(360), false), "card {width}px");
        assert_eq!(
            label.height(),
            label.measure(gtk4::Orientation::Vertical, -1).1
        );
        hud.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_show_with_no_area_shows_nothing() {
    if !test_env::require_profile("hud_text_room", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        let hud = hud("no-area");
        // The core names the area before every show; the library has no screen, width or
        // place of its own to fall back to.
        support::show_text(&hud, &"a line\n".repeat(200));
        support::pump_for(Duration::from_millis(300));
        assert!(
            !hud.window().is_visible(),
            "a card with no work area named was put on screen"
        );
        hud.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_thumbnail_takes_its_share_of_the_text_room() {
    if !test_env::require_profile("hud_text_room", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        let narrow = area(420);
        let hud = hud("thumbnail");
        hud.place_within(narrow);
        support::show_card(&hud, LayoutId::Tall, &"A very long place name ".repeat(8));
        let (width, _) = settled(&hud);

        assert!(
            width <= widest(narrow, true),
            "the card is {width}px wide, the core leaves {}px",
            widest(narrow, true)
        );
        hud.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_size_reported_for_placement_is_the_wrapped_size() {
    if !test_env::require_profile("hud_text_room", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        let hud = hud("reported");
        hud.place_within(area(360));
        support::show_text(&hud, LONG);
        let reported = HudSurface::placement(&hud).window().expect("an X11 window");

        let (width, height) = settled(&hud);
        let surface = hud.window().surface().expect("a surface");
        let scale = surface.scale_factor() as u32;
        assert_eq!(
            (reported.width, reported.height),
            (width * scale, height * scale)
        );
        hud.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_text_notice_after_a_card_is_fitted_without_the_thumbnail_room() {
    if !test_env::require_profile("hud_text_room", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        let narrow = area(600);
        let fresh = hud("fresh-text");
        fresh.place_within(narrow);
        support::show_text(&fresh, LONG);
        settled(&fresh);
        let expected = support::hud_label(&fresh).width();
        fresh.destroy();

        let hud = hud("after-card");
        hud.place_within(narrow);
        support::show_card(&hud, LayoutId::Tall, "Place");
        support::show_text(&hud, LONG);
        settled(&hud);
        let width = support::hud_label(&hud).width();

        assert_eq!(
            width, expected,
            "the text keeps the room of the previous card's thumbnail"
        );
        hud.destroy();
    });
}
