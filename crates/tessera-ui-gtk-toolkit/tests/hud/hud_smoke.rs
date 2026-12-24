// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK HUD announces layout switches, tiling-scope toggles and errors in
//! the session language, and one window follows consecutive announcements.
//!
//! Needs a display: the `x11` live session runs `cargo test -p tessera-ui-gtk --test hud hud_smoke::
//! -- --test-threads=1`.

use crate::support;

use std::time::Duration;

use gtk4::prelude::*;
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HUD_CARD, HUD_IDS, Hud, HudMessage, HudNotice, HudSurface, hud_text};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui_gtk_toolkit::GtkHud;

const LOCALES: [&str; 2] = ["en", "pt-BR"];

/// Layout switch, tiling toggle and error announcement for one locale.
fn announcements(localizer: &Localizer) -> [String; 3] {
    [
        hud_text(HudMessage::LayoutChanged(LayoutId::Tall), localizer),
        hud_text(HudMessage::ScopeChanged("Global"), localizer),
        hud_text(
            HudMessage::GeometryRejected {
                layout: LayoutId::Grid,
            },
            localizer,
        ),
    ]
}

use crate::support::atspi::{Announcements, registry_or_unrun};
use crate::support::{hud_detail, hud_label, settle, show_card, show_text};

/// How many thumbnails and how many icons stand beside the text of the card.
fn pictures(card: &gtk4::Box) -> (usize, usize) {
    fn icons(widget: &gtk4::Widget) -> usize {
        let mut count = usize::from(widget.is::<gtk4::Image>());
        let mut child = widget.first_child();
        while let Some(inner) = child {
            count += icons(&inner);
            child = inner.next_sibling();
        }
        count
    }
    let drawn = card
        .first_child()
        .and_then(|holder| holder.first_child())
        .and_downcast::<gtk4::DrawingArea>()
        .is_some_and(|area| area.content_width() == HUD_CARD.thumbnail_width as i32);
    (usize::from(drawn), icons(card.upcast_ref()))
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hud_announcements_are_localized_distinct_and_follow_each_other() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.hud_smoke");
        // Longer than the test: only the next announcement may change the card.
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );
        hud.place_within(crate::work_area());

        let per_locale: Vec<[String; 3]> = LOCALES
            .iter()
            .map(|tag| announcements(&Localizer::with_locale(tag)))
            .collect();

        for (tag, texts) in LOCALES.iter().zip(&per_locale) {
            for (i, text) in texts.iter().enumerate() {
                assert!(
                    !text.is_empty() && !text.contains('{') && !text.contains('$'),
                    "{tag}: announcement {i} left a placeable open: {text:?}"
                );
                assert!(
                    HUD_IDS.iter().all(|id| !text.contains(id)),
                    "{tag}: announcement {i} shows a raw catalog id: {text:?}"
                );
                assert!(
                    texts.iter().filter(|other| *other == text).count() == 1,
                    "{tag}: announcement {i} repeats another kind: {text:?}"
                );
            }
            // The names reach the text, so the interpolation is not lost.
            let (layout, grid) = if *tag == "en" {
                ("Main on left", "Grid")
            } else {
                ("Principal à esquerda", "Grade")
            };
            assert!(texts[0].contains(layout), "{tag}: {:?}", texts[0]);
            assert!(texts[1].contains("Global"));
            assert!(texts[2].contains(grid), "{tag}: {:?}", texts[2]);
        }
        let [en, pt] = [&per_locale[0], &per_locale[1]];
        // Each kind is announced by the catalogue of its locale: the same message differs
        // between the two languages, and the layout one opens with the localized word.
        for kind in 0..3 {
            assert_ne!(en[kind], pt[kind], "announcement {kind} is not localized");
        }
        for (tag, texts) in LOCALES.iter().zip(&per_locale) {
            let word = Localizer::with_locale(tag).text("hud-card-detail-layout");
            assert!(texts[0].starts_with(&word), "{tag}: {:?}", texts[0]);
        }

        // Six announcements, english then portuguese, through the one window.
        let label = hud_label(&hud);
        let mut previous = String::new();
        for text in per_locale.iter().flatten() {
            show_text(&hud, text);
            settle();
            assert_eq!(label.text().as_str(), text, "the label follows the latest");
            assert_ne!(label.text().as_str(), previous, "no stale text survives");
            assert!(hud.window().is_visible(), "the HUD stays up between texts");
            let (width, height) = hud.window().default_size();
            // The card is as wide as its text: it has a width, whatever the locale.
            assert!(width >= 1, "the card is measured for {text:?}");
            assert!(height >= 1, "the card is measured for {text:?}");
            previous = text.clone();
        }

        hud.destroy();
    });
}

/// A screen reader hears the text of every card one time, the first one included, without the
/// card ever having the focus or the reader having read the tree.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_screen_reader_hears_every_card_once() {
    if !registry_or_unrun("a_screen_reader_hears_every_card_once") {
        return;
    }
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.hud_spoken");
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );
        hud.place_within(crate::work_area());
        let announcements = Announcements::subscribe();
        for text in ["Windows: 1", "Windows: 2", "Windows: 2"] {
            announcements.clear();
            show_text(&hud, text);
            // The reader hears who speaks first.
            let text = format!("Tessera: {text}");
            let text = text.as_str();
            assert!(
                announcements.wait_for(text),
                "{text:?} is spoken; heard {:?}",
                announcements.all()
            );
            support::pump_for(Duration::from_millis(500));
            assert!(hud.window().is_mapped());
            assert!(!hud.window().can_focus());
            let all = announcements.all();
            assert_eq!(all.len(), 1, "{text:?} is spoken once: {all:?}");
        }
        hud.destroy();
    });
}

/// The HUD card: the layout
/// thumbnail with the icon of Tessera on its corner, then the name over a smaller line.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_card_is_the_thumbnail_with_the_icon_then_the_title_over_the_detail() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.hud_card_parts");
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );
        hud.place_within(crate::work_area());
        show_card(&hud, LayoutId::Tall, "Main (DP-2)");
        settle();

        let card = hud
            .window()
            .child()
            .and_downcast::<gtk4::Box>()
            .expect("the HUD window holds its card");
        assert_eq!(card.spacing(), HUD_CARD.spacing as i32);
        assert_eq!(pictures(&card), (1, 1), "a drawing and an icon");
        let thumbnail = card
            .first_child()
            .and_then(|holder| holder.first_child())
            .and_downcast::<gtk4::DrawingArea>()
            .expect("the card starts with the layout thumbnail");
        assert_eq!(
            (thumbnail.content_width(), thumbnail.content_height()),
            (
                HUD_CARD.thumbnail_width as i32,
                HUD_CARD.thumbnail_height() as i32
            )
        );
        assert_eq!(
            thumbnail.accessible_role(),
            gtk4::AccessibleRole::Presentation
        );
        let text = card
            .last_child()
            .and_downcast::<gtk4::Box>()
            .expect("the card ends with its text");
        assert_eq!(text.orientation(), gtk4::Orientation::Vertical);
        let title = hud_label(&hud);
        assert_eq!(title.text(), "Main on left");
        assert!(title.has_css_class("tessera-hud-title"));
        assert_eq!(
            title.accessible_role(),
            gtk4::AccessibleRole::Alert,
            "the title is the announcing widget"
        );
        let detail = hud_detail(&hud).expect("the detail sits under the title");
        assert!(detail.has_css_class("tessera-hud-detail"));
        assert_eq!(detail.text(), "Main (DP-2)");
        assert!(detail.is_visible());
        // Two classes with the same keyframes, swapped on every announcement:
        // a new animation name restarts the entrance without a blank frame.
        let entering = |card: &gtk4::Box| {
            ["tessera-hud-in-0", "tessera-hud-in-1"].map(|class| card.has_css_class(class))
        };
        let first = entering(&card);
        assert!(first[0] ^ first[1], "the entrance plays: {first:?}");

        show_text(&hud, "1 window");
        settle();
        assert_ne!(
            entering(&card),
            first,
            "the next announcement plays it again"
        );
        assert!(
            hud_detail(&hud).is_none(),
            "a notice without detail has one line"
        );

        hud.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_card_grows_with_a_long_announcement_while_the_work_area_has_room() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.hud_width");
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );

        // The core's text room is what stops it growing (`hud_text_room`): here it is ample.
        hud.place_within(Rect::new(0, 0, 3840, 2000).expect("a work area"));
        show_text(&hud, "Windows: 1");
        let (short, short_height) = hud.window().default_size();

        show_text(
            &hud,
            "Layout: a very long arrangement name that no fixed width could hold",
        );
        let (long, height) = hud.window().default_size();
        assert!(
            long > short,
            "a long text widens the card, got {long} after {short}"
        );
        assert_eq!(
            height, short_height,
            "the long text stays on one line like the short one"
        );

        hud.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_notice_draws_the_layout_thumbnail_beside_its_name() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.hud_thumbnail");
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );
        let card = hud
            .window()
            .child()
            .and_downcast::<gtk4::Box>()
            .expect("the HUD window holds its card");
        show_card(&hud, LayoutId::Tall, "Work · 2 <windows>");
        let label = hud_label(&hud);
        assert_eq!(label.text(), "Main on left");
        let detail = hud_detail(&hud).expect("the detail sits under the name");
        // Plain text, not markup: the angle brackets show as typed.
        assert_eq!(detail.text(), "Work · 2 <windows>");
        assert!(!label.uses_markup() && !detail.uses_markup());
        assert_eq!(pictures(&card), (1, 1));

        show_text(&hud, "1 window");
        assert_eq!(
            pictures(&card),
            (0, 1),
            "without a layout: the icon, the text"
        );
        assert_eq!(label.text(), "1 window");

        hud.destroy();
    });
}

/// The card holds the parts the tree declares and nothing else: the title, the detail when the
/// notice has one, the thumbnail when it names a layout, and the icon of Tessera once.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_card_shows_exactly_the_parts_the_tree_declares() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.hud_parts");
        let localizer = Localizer::with_locale("en");
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_secs(60),
            &localizer,
        );
        let card = hud
            .window()
            .child()
            .and_downcast::<gtk4::Box>()
            .expect("the HUD window holds its card");

        for notice in [
            HudNotice::layout_card(LayoutId::Tall, Some("Main (DP-2)"), Some(3), &localizer),
            HudNotice::layout_card(LayoutId::Tall, None, None, &localizer),
            HudNotice::from("1 window".to_owned()),
        ] {
            let tree = Hud::tree(&notice);
            let parts = HudParts::of(&tree).expect("the notice builds a HUD tree");
            hud.show(&tree);
            settle();

            let title = hud_label(&hud);
            let resolve = |node: &tessera_ui::toolkit::component::TreeNode| {
                node.text
                    .as_ref()
                    .expect("a line of the card has text")
                    .resolve(&localizer)
            };
            assert_eq!(title.text(), resolve(parts.title));
            let detail = hud_detail(&hud);
            assert_eq!(
                detail.map(|label| label.text().to_string()),
                parts.detail.map(resolve),
                "the detail line is there when the tree has one"
            );
            assert_eq!(
                pictures(&card),
                (usize::from(parts.thumbnail.is_some()), 1),
                "every card has the icon once"
            );
        }

        hud.destroy();
    });
}
