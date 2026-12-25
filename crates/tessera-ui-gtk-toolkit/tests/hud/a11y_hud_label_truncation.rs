// SPDX-License-Identifier: GPL-3.0-or-later
//! Proves the GTK heads-up display never truncates or ellipsizes its text in
//! any of the 10 shipped locales at normal and doubled text scale (WCAG 1.4.4). The core
//! says how wide the text may be (`fit_card(..).text_room`): the label wraps inside that room
//! and the card grows in height, so the whole text stays on the label a screen reader reads.
//!
//! Run with:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test a11y_hud_label_truncation`.

use crate::{support, test_env};

use std::time::Duration;

use gtk4::prelude::*;
use support::hud_label;
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::hud::{HudMessage, HudSurface, fit_card, hud_text};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::GtkHud;

/// Generates all representative HUD messages for `localizer`.
fn sample_messages(localizer: &Localizer) -> Vec<String> {
    let mut messages: Vec<String> = LayoutId::ALL
        .iter()
        .map(|id| hud_text(HudMessage::LayoutChanged(*id), localizer))
        .collect();
    messages.extend([
        hud_text(HudMessage::ScopeChanged("All Outputs (global)"), localizer),
        hud_text(HudMessage::ArrangementChanged("Tiled Mode"), localizer),
        hud_text(
            HudMessage::GeometryAdjusted {
                requested: "1280x720+100+100",
                effective: "1280x712+100+100",
            },
            localizer,
        ),
        hud_text(
            HudMessage::GeometryRejected {
                layout: LayoutId::Tall,
            },
            localizer,
        ),
        hud_text(HudMessage::WindowCount(42), localizer),
        hud_text(
            HudMessage::WindowNotPlaced {
                app: "org.gnome.Terminal",
            },
            localizer,
        ),
        hud_text(HudMessage::McpAgentsChanged(3), localizer),
    ]);

    // Also test hud-overflow-applied message which can be shown by the daemon
    let mut overflow_args = tessera_i18n::FluentArgs::new();
    overflow_args.set("policy", "float");
    overflow_args.set("window", "org.xfce.very-long-window-name-identifier");
    messages.push(localizer.text_with("hud-overflow-applied", &overflow_args));
    // Sample with no break opportunities (80 repeated chars): it breaks inside the word, never cut.
    messages.push("W".repeat(80));

    messages
}

/// Helper to create a HUD for testing in an isolated app.
fn create_hud(app: &gtk4::Application) -> GtkHud {
    GtkHud::with_options(
        app,
        DrawnValues::DEFAULT,
        Duration::from_secs(60),
        &Localizer::with_locale("en"),
    )
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hud_labels_wrap_inside_the_core_text_room_instead_of_being_cut_across_all_locales_and_scales() {
    if !test_env::require_profile(
        "hud_labels_wrap_inside_the_core_text_room_instead_of_being_cut_across_all_locales_and_scales",
        &["x11", "x11-xfwm4-compositor", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.hud_wrap_audit");

        let hud = create_hud(&app);
        let label = hud_label(&hud);
        // A narrow work area, so the longer messages need more than the room the core leaves.
        let work = Rect::new(0, 0, 360, 900).expect("a work area");
        hud.place_within(work);
        let room = i32::try_from(fit_card(&DrawnValues::DEFAULT.hud, work, false, None).text_room)
            .expect("a text room");

        let settings = gtk4::Settings::default().expect("GTK settings");
        let base_dpi = settings.gtk_xft_dpi();

        let mut total_checks = 0;
        let mut wrapped = 0;
        let mut locales_seen = 0;

        for &scale_multiplier in &[1, 2] {
            let _restore = support::RestoreDpi::set(&settings, base_dpi * scale_multiplier);

            for locale in shipped_locales() {
                if scale_multiplier == 1 {
                    locales_seen += 1;
                }
                let localizer = Localizer::with_locale(locale);
                let messages = sample_messages(&localizer);
                assert!(
                    !messages.is_empty(),
                    "sample messages list must not be empty"
                );

                for msg in &messages {
                    support::show_text(&hud, msg);
                    support::settle();
                    let at = format!("in locale '{locale}' at scale {scale_multiplier}x: '{msg}'");

                    // 1. The label wraps and never ellipsizes: a line that does not fit goes on.
                    assert!(label.wraps(), "HUD primary label must wrap {at}");
                    assert_eq!(
                        label.ellipsize(),
                        gtk4::pango::EllipsizeMode::None,
                        "HUD primary label must not ellipsize {at}"
                    );

                    // 2. The text is whole on the label an assistive technology reads.
                    assert_eq!(
                        label.text(),
                        msg.as_str(),
                        "the label holds the whole text {at}"
                    );

                    // 3. The card is as wide as the text up to the room the core leaves, and as
                    //    high as the text wrapped to that width.
                    let (_, nat_width, _, _) = label.measure(gtk4::Orientation::Horizontal, -1);
                    let text_width = nat_width.min(room);
                    let (_, text_height, _, _) =
                        label.measure(gtk4::Orientation::Vertical, text_width);
                    let (win_w, win_h) = hud.window().default_size();
                    assert!(
                        win_w >= text_width,
                        "HUD window ({win_w}px) is narrower than its text ({text_width}px) {at}"
                    );
                    assert!(
                        win_h >= text_height,
                        "HUD window ({win_h}px) is lower than the wrapped text ({text_height}px) {at}"
                    );
                    if nat_width > room {
                        let (_, one_line, _, _) =
                            label.measure(gtk4::Orientation::Vertical, nat_width);
                        assert!(
                            text_height > one_line,
                            "a text wider than the room ({room}px) wraps {at}"
                        );
                        wrapped += 1;
                    }

                    total_checks += 1;
                }
            }
        }

        // Vacuity check: ensure we covered all 10 locales and multiple messages, and that the
        // narrow room made some of them wrap.
        assert_eq!(locales_seen, 10, "must test all 10 shipped locales");
        assert!(
            total_checks >= 220,
            "expected at least 220 test cases (11 msgs * 10 locales * 2 scales), got {total_checks}"
        );
        assert!(wrapped > 0, "no message was wider than the text room");

        hud.destroy();
    });
}
