// SPDX-License-Identifier: GPL-3.0-or-later
//! The ink of a notice glyph on its ground. Its strokes are thinner than a pixel, so it holds the
//! contrast of small text.

use tessera_ui::toolkit::names::Color;

use super::{Rgb, role};

pub(super) fn notice_ink(ink: Color, ground: Color, dark: bool) -> Rgb {
    use tessera_ui::toolkit::names::ColorScheme;
    let rgb = |role_name| {
        let [r, g, b, _] = role(role_name, dark).into_rgba8();
        [r, g, b]
    };
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    let [r, g, b] = tessera_ui::accent::legible_text(rgb(ink), &[rgb(ground)], scheme);
    Rgb::from_rgb8(r, g, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notice_icons_keep_the_contrast_of_small_text_in_both_themes() {
        let channels = |color: Rgb| {
            let [r, g, b, _] = color.into_rgba8();
            [r, g, b].map(f64::from)
        };
        for dark in [false, true] {
            for ground in [Color::Card, Color::WindowBackground] {
                for ink in [
                    Color::Accent,
                    Color::Danger,
                    Color::Warning,
                    Color::Success,
                    Color::DisabledText,
                ] {
                    let ratio = tessera_ui::wcag::contrast_ratio(
                        channels(notice_ink(ink, ground, dark)),
                        channels(role(ground, dark)),
                    );
                    assert!(ratio >= 4.5, "{ink:?} on {ground:?}, dark={dark}: {ratio}");
                }
            }
        }
    }
}
