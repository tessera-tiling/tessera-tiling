// SPDX-License-Identifier: GPL-3.0-or-later
//! The core, not a library, says how much room the HUD text has and where the
//! card sits in the work area.

use tessera_core::geometry::Rect;
use tessera_ui::hud::{HUD_CARD, HudCard, fit_card};

fn area(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).unwrap()
}

/// Width the card's padding takes around the text, and the thumbnail and its spacing.
fn aside(thumbnail: bool) -> u32 {
    let beside = if thumbnail {
        HUD_CARD.thumbnail_width + HUD_CARD.spacing
    } else {
        0
    };
    HUD_CARD.padding_left + HUD_CARD.padding_right + beside
}

#[test]
fn swap_card_uses_the_prototype_width_and_stays_in_the_work_area() {
    use tessera_ui::hud::fit_swap_card;
    let narrow = area(-430, 25, 430, 900);
    let wide = area(0, 0, 1120, 900);
    assert_eq!(fit_swap_card(&HUD_CARD, narrow, None).text_room, 342);
    assert_eq!(fit_swap_card(&HUD_CARD, wide, None).text_room, 456);
    assert_eq!(tessera_ui::hud::swap_picture_width(127), None);
    assert_eq!(tessera_ui::hud::swap_picture_width(128), Some(32));
    let card = fit_swap_card(&HUD_CARD, narrow, Some(300)).card.unwrap();
    assert_eq!(card.width(), 406);
    assert_eq!(card.height(), 362);
    assert_eq!(card.x(), -418);
    assert!(card.y() >= narrow.y());
    assert!(card.y() + card.height() as i32 <= narrow.y() + narrow.height() as i32);
    assert!(
        fit_swap_card(&HUD_CARD, area(0, 0, 40, 900), Some(300))
            .card
            .is_none()
    );
    assert!(
        fit_swap_card(&HUD_CARD, area(0, 0, 430, 100), Some(300))
            .card
            .is_none()
    );
}

#[test]
fn a_wide_work_area_leaves_its_width_less_padding_spacing_and_thumbnail() {
    let work = area(0, 0, 1920, 1040);
    assert_eq!(
        fit_card(&HUD_CARD, work, true, None).text_room,
        1920 - aside(true)
    );
    assert_eq!(
        fit_card(&HUD_CARD, work, false, None).text_room,
        1920 - aside(false)
    );
}

#[test]
fn a_narrow_work_area_leaves_what_the_chrome_does_not_take() {
    let narrow = area(0, 0, 200, 300);
    assert_eq!(
        fit_card(&HUD_CARD, narrow, true, None).text_room,
        200 - aside(true)
    );
    assert_eq!(
        fit_card(&HUD_CARD, narrow, false, None).text_room,
        200 - aside(false)
    );
}

#[test]
fn the_text_room_never_goes_below_zero() {
    for width in [1, aside(true) - 1, aside(true)] {
        let tiny = area(0, 0, width, 100);
        assert_eq!(
            fit_card(&HUD_CARD, tiny, true, None).text_room,
            0,
            "width {width}"
        );
    }
}

#[test]
fn without_a_measure_there_is_no_card() {
    assert_eq!(
        fit_card(&HUD_CARD, area(0, 0, 1920, 1040), true, None).card,
        None
    );
}

#[test]
fn the_card_is_as_wide_as_its_content_and_centred_across() {
    let card = fit_card(&HUD_CARD, area(0, 0, 1920, 1040), false, Some((300, 40)))
        .card
        .unwrap();
    assert_eq!(card.width(), 300 + aside(false));
    assert_eq!(
        card.height(),
        40 + HUD_CARD.padding_top + HUD_CARD.padding_bottom
    );
    assert_eq!(card.x(), (1920 - card.width() as i32) / 2);
}

#[test]
fn the_thumbnail_sets_the_height_when_it_is_taller_than_the_text() {
    let card = fit_card(&HUD_CARD, area(0, 0, 1920, 1040), true, Some((100, 20)))
        .card
        .unwrap();
    assert_eq!(card.width(), 100 + aside(true));
    assert_eq!(
        card.height(),
        HUD_CARD.thumbnail_height() + HUD_CARD.padding_top + HUD_CARD.padding_bottom
    );
}

#[test]
fn the_card_stays_inside_an_offset_work_area() {
    let work = area(-1280, 100, 1280, 300);
    // A tall card would put its centre past the bottom; the clamp holds it in.
    let card = fit_card(&HUD_CARD, work, false, Some((1000, 240)))
        .card
        .unwrap();
    assert!(card.x() >= work.x() && card.y() >= work.y());
    assert!(card.x() + card.width() as i32 <= work.x() + work.width() as i32);
    assert!(card.y() + card.height() as i32 <= work.y() + work.height() as i32);
}

#[test]
fn a_card_that_does_not_fit_is_not_placed() {
    let work = area(0, 0, 400, 300);
    assert_eq!(fit_card(&HUD_CARD, work, false, Some((400, 20))).card, None);
    assert_eq!(
        fit_card(&HUD_CARD, work, false, Some((100, 300))).card,
        None
    );
}

/// The card the core fits is the one it is given: its padding, spacing and thumbnail decide
/// the text room and the rectangle, and the card sits where its own
/// [`HudCard::vertical_center_percent`] puts it — never the default constant's values.
#[test]
fn the_card_and_the_text_room_follow_the_declared_card_values() {
    let look = HudCard {
        padding_top: 3,
        padding_right: 5,
        padding_bottom: 7,
        padding_left: 11,
        spacing: 13,
        thumbnail_width: 40,
        vertical_center_percent: 80,
        ..HUD_CARD
    };
    let work = area(0, 0, 1920, 1040);
    // 11 + 5 padding beside the text, 40 + 13 for the thumbnail and its gap.
    assert_eq!(
        fit_card(&look, work, true, None).text_room,
        1851,
        "{look:?}"
    );
    assert_eq!(
        fit_card(&look, work, false, None).text_room,
        1904,
        "{look:?}"
    );
    // 100 + 69 wide; the 40-wide thumbnail is 25 high beside a 20-high line; 3 + 7 above and
    // below. Across: (1920 - 169) / 2 = 875. At 80 % of the 1040-high area the centre is
    // 832, so the top is 832 - 35 / 2 = 815.
    assert_eq!(
        fit_card(&look, work, true, Some((100, 20))).card,
        Some(area(875, 815, 169, 35)),
        "{look:?}"
    );
    // Without the thumbnail: 300 + 16 wide, 40 + 10 high, (1920 - 316) / 2 = 802 across,
    // 832 - 50 / 2 = 807 down.
    assert_eq!(
        fit_card(&look, work, false, Some((300, 40))).card,
        Some(area(802, 807, 316, 50)),
        "{look:?}"
    );
}

mod screen {
    use super::area;
    use tessera_core::geometry::Point;
    use tessera_ui::hud::{HudScreen, hud_screen};

    const LEFT: (i32, i32, u32, u32) = (0, 0, 1000, 800);
    const RIGHT: (i32, i32, u32, u32) = (1000, 0, 1000, 800);

    fn screens() -> [tessera_core::geometry::Rect; 2] {
        [
            area(LEFT.0, LEFT.1, LEFT.2, LEFT.3),
            area(RIGHT.0, RIGHT.1, RIGHT.2, RIGHT.3),
        ]
    }

    fn flagged(
        rects: [tessera_core::geometry::Rect; 2],
        focused: Option<usize>,
        primary: Option<usize>,
    ) -> Vec<HudScreen> {
        rects
            .into_iter()
            .enumerate()
            .map(|(i, rect)| HudScreen {
                rect,
                focused: focused == Some(i),
                primary: primary == Some(i),
            })
            .collect()
    }

    fn reported() -> Vec<HudScreen> {
        flagged(screens(), None, None)
    }

    #[test]
    fn the_screen_holding_the_focused_windows_centre_wins_over_the_pointer() {
        // The window straddles both screens; its centre (1100) is on the right.
        let window = area(900, 100, 400, 200);
        let got = hud_screen(&reported(), Some(window), Some(Point::new(10, 10)));
        assert_eq!(got, Some(screens()[1]));
    }

    #[test]
    fn without_a_focused_window_the_pointer_picks_the_screen() {
        assert_eq!(
            hud_screen(&reported(), None, Some(Point::new(1500, 700))),
            Some(screens()[1])
        );
    }

    #[test]
    fn a_window_centre_off_every_screen_falls_back_to_the_pointer() {
        let window = area(5000, 5000, 100, 100);
        assert_eq!(
            hud_screen(&reported(), Some(window), Some(Point::new(10, 10))),
            Some(screens()[0])
        );
    }

    #[test]
    fn with_neither_held_the_first_screen_is_used() {
        let window = area(5000, 5000, 100, 100);
        assert_eq!(
            hud_screen(&reported(), Some(window), Some(Point::new(-9, -9))),
            Some(screens()[0])
        );
        assert_eq!(
            hud_screen(&reported(), None, Some(Point::new(9000, 9))),
            Some(screens()[0])
        );
    }

    #[test]
    fn an_unknown_pointer_and_no_window_fall_to_the_first_screen() {
        assert_eq!(hud_screen(&reported(), None, None), Some(screens()[0]));
    }

    #[test]
    fn without_focus_or_pointer_the_focused_output_wins_over_the_primary_one() {
        let on = flagged(screens(), Some(1), Some(0));
        assert_eq!(hud_screen(&on, None, None), Some(screens()[1]));
    }

    #[test]
    fn without_focus_or_pointer_the_primary_output_wins_over_a_first_one_that_is_neither() {
        let on = flagged(screens(), None, Some(1));
        assert_eq!(hud_screen(&on, None, None), Some(screens()[1]));
    }

    #[test]
    fn no_screens_gives_none() {
        assert_eq!(hud_screen(&[], None, Some(Point::new(0, 0))), None);
    }
}

#[test]
fn hud_appearance_preserves_each_native_fallback() {
    use tessera_ui::hud::{
        HUD_BUTTON, HUD_CARD, HUD_CARD_MATERIAL_FILL, HUD_SCHEME, HudCard, center_hud_fields,
        hud_picture_scheme,
    };
    use tessera_ui::toolkit::names::ColorScheme;
    let card = HudCard {
        shadow_blur: 19,
        shadow_offset_y: 11,
        ..HUD_CARD
    };
    assert_eq!(card.symmetric_shadow_room(), 30);
    let flat = card.gtk_surface(false, false);
    assert_eq!(
        (
            flat.radius,
            flat.background.alpha,
            flat.shadow_blur,
            flat.shadow_offset_y
        ),
        (0, 100, 0, 0)
    );
    assert_eq!(card.gtk_surface(true, false), card);
    assert_eq!(
        card.gtk_surface(false, true).badge_room(),
        card.badge_room()
    );
    assert_eq!(card.material_fill(), HUD_CARD_MATERIAL_FILL);
    assert_eq!(flat.material_fill(), flat.background);
    assert_eq!(card.border_ink(), card.text);
    assert_eq!(card.material_border().0, 0.5);
    assert_eq!(card.material_border().1, [1.0, 1.0, 1.0, 46.0 / 255.0]);
    let outlined = card.with_more_contrast();
    let ink = outlined.text.resolve(HUD_SCHEME == ColorScheme::Dark);
    assert_eq!(
        outlined.material_border().0,
        f64::from(outlined.border_width)
    );
    assert_eq!(
        outlined.material_border().1,
        [
            f64::from(ink.red) / 255.,
            f64::from(ink.green) / 255.,
            f64::from(ink.blue) / 255.,
            f64::from(ink.alpha_percent) / 100.,
        ]
    );
    assert_eq!(hud_picture_scheme(None), ColorScheme::Dark);
    assert_eq!(hud_picture_scheme(Some(true)), ColorScheme::Dark);
    assert_eq!(hud_picture_scheme(Some(false)), ColorScheme::Light);
    assert!(!center_hud_fields(1));
    assert!(center_hud_fields(2));
    assert_eq!(HUD_BUTTON.width(90, 70), 70);
    assert_eq!(HUD_BUTTON.width(90, 4096), 90 + 2 * HUD_BUTTON.padding);
}
