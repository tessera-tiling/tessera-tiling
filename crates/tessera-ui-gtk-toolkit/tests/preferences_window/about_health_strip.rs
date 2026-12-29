// SPDX-License-Identifier: GPL-3.0-or-later
//! The Session health strip of the About page is a grid (`.health-strip`): four cards on one
//! line in the wide window, two by two in the narrow one, each card leading with its glyph.
//!
//! Needs a display: the `x11-bare` live session runs `cargo test -p tessera-ui-gtk --test
//! preferences_window about_health_strip -- --test-threads=1`.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_health_cards_share_a_line_wide_and_stand_two_by_two_narrow() {
    gtk4::test_synced(|| {
        let app = support::application("about-health-strip");
        let model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("en"),
        );
        let services =
            PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        let root = window.clone().upcast::<gtk4::Widget>();
        support::section_stack(&root).set_visible_child_name("about");
        for (width, lines) in [(1120, 1), (430, 2)] {
            tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
            window.set_default_size(width, 780);
            support::settle_layout();
            let cards: Vec<_> = support::descendants(&root)
                .into_iter()
                .filter(|w| w.is_mapped() && w.has_css_class("tessera-health-card"))
                .collect();
            assert_eq!(cards.len(), 4, "four health cards at {width}px");
            let mut tops: Vec<i32> = cards
                .iter()
                .map(|card| card.compute_bounds(&root).expect("card bounds").y() as i32)
                .collect();
            tops.sort_unstable();
            tops.dedup();
            assert_eq!(
                tops.len(),
                lines,
                "cards stand on {lines} line(s) at {width}px"
            );
            let mut circled = 0;
            for card in &cards {
                let parts = support::descendants(card);
                let glyph = parts
                    .iter()
                    .find(|w| w.is::<gtk4::Image>() || w.is::<gtk4::DrawingArea>())
                    .expect("each health card leads with a glyph");
                if card.has_css_class("tessera-level-success")
                    || card.has_css_class("tessera-level-failure")
                {
                    assert!(
                        glyph.is::<gtk4::DrawingArea>(),
                        "a granted or denied card leads circled"
                    );
                    circled += 1;
                }
                let title = parts
                    .iter()
                    .find(|w| w.is::<gtk4::Label>())
                    .expect("each health card has a title");
                let bounds = |w: &gtk4::Widget| w.compute_bounds(card).expect("bounds");
                let (g, t) = (bounds(glyph), bounds(title));
                assert!(g.x() + g.width() <= t.x() + 1.0, "glyph has its own column");
                let middle = |b: &gtk4::graphene::Rect| b.y() + b.height() / 2.0;
                let card_middle = card.height() as f32 / 2.0;
                assert!(
                    (middle(&g) - card_middle).abs() <= 2.0,
                    "glyph is centred in the card at {width}px"
                );
                let (top, bottom) = parts
                    .iter()
                    .filter(|w| w.is::<gtk4::Label>() && w.is_mapped())
                    .map(bounds)
                    .fold((f32::MAX, 0.0_f32), |(a, b), r| {
                        (a.min(r.y()), b.max(r.y() + r.height()))
                    });
                assert!(
                    ((top + bottom) / 2.0 - card_middle).abs() <= 3.0,
                    "title and status stand centred in the card at {width}px"
                );
            }
            assert!(circled > 0, "a card at {width}px leads with a circled mark");
        }
        window.destroy();
    });
}

/// Each health card holds its glyph where the core reserves it (`Solver::pad` of a status card
/// with a symbol): inside the core's card margin and the banner's inline padding, then the icon side
/// and the banner's gap before the text. A card that holds less is narrower than the core's
/// column, so a reader of its natural width counts more columns than the core lays out.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_health_cards_hold_the_glyph_and_gap_the_core_reserves() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    use tessera_ui::toolkit::component::Look;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{TranslationTable, margin_of};
    use tessera_ui::toolkit::names::Measure;
    use tessera_ui_tables::gtk::GnomeHig;

    gtk4::test_synced(|| {
        let app = support::application("about-health-glyph-room");
        let model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("en"),
        );
        let state = tessera_ui::preferences::AboutState::new(
            model.clone(),
            Rc::new(Localizer::with_locale("en")),
        );
        let page = tessera_ui::preferences::pages::about::page(
            &NodeId::root(Surface::Preferences).child("content"),
            &state,
            &model,
        );
        let strip = page
            .children
            .iter()
            .find(|node| node.id.name() == Some("health"))
            .expect("core health strip");
        let services =
            PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        let root = window.clone().upcast::<gtk4::Widget>();
        support::section_stack(&root).set_visible_child_name("about");
        tessera_ui_gtk_toolkit::preferences::hold_width(&window, 1120);
        window.set_default_size(1120, 780);
        support::settle_layout();
        let drawn = DrawnValues::DEFAULT;
        let banner = drawn
            .look_box(Look::StatusBanner)
            .expect("a status card has a box of its own");
        let icon = GnomeHig.metric(Measure::IconSide) as f32;
        let gap = banner.gap.expect("a status card spaces its glyph") as f32;
        let cards: Vec<_> = support::descendants(&root)
            .into_iter()
            .filter(|w| w.is_mapped() && w.has_css_class("tessera-health-card"))
            .collect();
        assert_eq!(cards.len(), 4, "four health cards");
        assert_eq!(strip.children.len(), cards.len(), "core and GTK card count");
        for (card, declared) in cards.iter().zip(&strip.children) {
            let glyph_start = (margin_of(declared, &drawn) + banner.padding_inline) as f32;
            let slot = card.parent().expect("a card stands in its slot");
            let parts = support::descendants(card);
            let glyph = parts
                .iter()
                .find(|w| w.is::<gtk4::Image>() || w.is::<gtk4::DrawingArea>())
                .expect("each health card leads with a glyph");
            let title = parts
                .iter()
                .find(|w| w.is::<gtk4::Label>())
                .expect("each health card has a title");
            let bounds = |w: &gtk4::Widget| w.compute_bounds(&slot).expect("bounds");
            let (g, t) = (bounds(glyph), bounds(title));
            let name = title.downcast_ref::<gtk4::Label>().map(|l| l.text());
            assert_eq!(
                (g.x(), g.width(), t.x()),
                (glyph_start, icon, glyph_start + icon + gap),
                "{name:?}: glyph start, glyph side and text start"
            );
        }
        window.destroy();
    });
}
