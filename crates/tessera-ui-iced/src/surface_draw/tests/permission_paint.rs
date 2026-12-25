// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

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
