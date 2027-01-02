// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn permission_and_secondary_paint() {
    let bytes = |color: Rgb| {
        let [r, g, b, _] = color.into_rgba8();
        [r, g, b]
    };
    for dark in [false, true] {
        let theme = theme(dark);
        let track = role(DrawnValues::DEFAULT.levels().0, dark);
        assert_ne!(
            track,
            role(Color::Card, dark),
            "a free level shows on its card"
        );
        let paint = tessera_ui::accent::AccentPaint::new(
            bytes(theme.extended_palette().primary.base.color),
            dark,
            bytes(track),
        );
        tessera_ui_test_support::conformance::assert_permission_paint(
            paint,
            bytes(role(Color::Text, dark)),
            false,
            bytes(look::role_in_theme(
                Color::SecondaryText,
                dark,
                &theme,
                || false,
            )),
            &[
                bytes(role(Color::Card, dark)),
                bytes(role(Color::WindowBackground, dark)),
            ],
            |chosen| {
                let style = Style {
                    levels: Some((DrawnValues::DEFAULT.levels(), chosen)),
                    ..Style::default()
                };
                let level = button_style(&style, &theme, button::Status::Active, dark);
                let Some(iced::Background::Color(fill)) = level.background else {
                    panic!("missing level fill")
                };
                (bytes(fill), bytes(level.text_color))
            },
        );
    }
}

#[test]
fn the_outline_of_a_chosen_level_and_the_focus_ring_stand_out_from_the_page() {
    use tessera_ui::toolkit::design_values::DesignValues;
    let channels = |color: Rgb| {
        let [r, g, b, _] = color.into_rgba8();
        [r, g, b].map(f64::from)
    };
    let previous = tessera_ui::accent::user_accent();
    for accent in [None, Some([0, 0, 255]), Some([255, 255, 0])] {
        tessera_ui::plugin::notify_accent(accent);
        for dark in [false, true] {
            let theme = theme(dark);
            let level = |chosen| {
                let style = Style {
                    levels: Some((DrawnValues::DEFAULT.levels(), chosen)),
                    ..Style::default()
                };
                button_style(&style, &theme, button::Status::Active, dark).border
            };
            let outline = level(true);
            assert_eq!(outline.width, DesignValues::LEVEL_OUTLINE_PX as f32);
            for ground in [Color::Card, Color::WindowBackground] {
                for line in [outline.color, role(Color::Focus, dark)] {
                    let ratio = tessera_ui::wcag::contrast_ratio(
                        channels(line),
                        channels(role(ground, dark)),
                    );
                    assert!(
                        ratio >= 3.0,
                        "{accent:?}, {line:?} on {ground:?}, dark={dark}: {ratio}"
                    );
                }
            }
            let plain = button::secondary(&theme, button::Status::Active).border;
            assert_eq!(level(false), plain);
            assert_eq!(
                button_look::level_edge(&theme, true),
                theme.extended_palette().primary.base.color
            );
        }
    }
    tessera_ui::plugin::notify_accent(previous);
}

/// The ring of an accent in force is that accent as the core paints it. Only the stock accent, which
/// is too weak on the dark card, gets a stronger ring.
#[test]
fn no_accent_gives_a_weaker_focus_ring_than_its_own_paint() {
    let previous = tessera_ui::accent::user_accent();
    let steps = [0, 51, 102, 153, 204, 255];
    let accents = steps.iter().flat_map(|&r| {
        steps
            .iter()
            .flat_map(move |&g| steps.map(|b| Some([r, g, b])))
    });
    for accent in accents.chain([None]) {
        tessera_ui::plugin::notify_accent(accent);
        for dark in [false, true] {
            let ratio = |line, ground| {
                let [line, ground] = [line, ground].map(|color| {
                    let [r, g, b, _] = role(color, dark).into_rgba8();
                    [r, g, b].map(f64::from)
                });
                tessera_ui::wcag::contrast_ratio(line, ground)
            };
            for ground in [Color::Card, Color::WindowBackground] {
                let (ring, paint) = (ratio(Color::Focus, ground), ratio(Color::Accent, ground));
                assert!(
                    ring >= paint.max(3.0),
                    "{accent:?} on {ground:?}, dark={dark}: ring {ring}, paint {paint}"
                );
            }
        }
    }
    tessera_ui::plugin::notify_accent(previous);
}

#[test]
fn ordinary_outlines_and_disabled_text_keep_their_paint() {
    for dark in [false, true] {
        let outline = theme(dark).extended_palette().background.strong.color;
        for color in [Color::Outline, Color::Separator] {
            assert_eq!(role(color, dark), outline);
        }
        let [r, g, b] = Color::DisabledText.srgb(dark);
        assert_eq!(role(Color::DisabledText, dark), Rgb::from_rgb8(r, g, b));
    }
}

#[test]
fn secondary_ink_respects_the_native_contrast_preference() {
    let theme = Theme::custom(
        String::from("White"),
        iced::theme::Palette {
            background: Rgb::WHITE,
            ..Theme::Light.palette()
        },
    );
    let ratio = |ink: Rgb, ground: Rgb| {
        let bytes = |color: Rgb| {
            let [r, g, b, _] = color.into_rgba8();
            [r, g, b].map(f64::from)
        };
        tessera_ui::wcag::contrast_ratio(bytes(ink), bytes(ground))
    };
    let high = look::role_in_theme(Color::SecondaryText, false, &theme, || true);
    let palette = theme.extended_palette();

    for ground in [
        palette.background.base.color,
        palette.background.weakest.color,
    ] {
        assert!(ratio(high, ground) >= 7.0);
    }
}
