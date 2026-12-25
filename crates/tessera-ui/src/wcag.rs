// SPDX-License-Identifier: GPL-3.0-or-later
//! WCAG 2 contrast arithmetic on opaque sRGB colours (`0.0..=255.0` channels),
//! shared by the contrast tests of the UI crates.
/// WCAG AA minimum contrast ratio for normal-sized text.
pub const AA_NORMAL_TEXT_RATIO: f64 = 4.5;

use crate::toolkit::names::{Color, ColorScheme, ThemePalette};

/// The contrast of the text on its ground from which a palette counts as one of high contrast:
/// yellow on black has 19.6, black on the light grey of Qt's own palette 18.3.
pub const HIGH_CONTRAST_PALETTE_RATIO: f64 = 19.0;
/// WCAG AAA minimum contrast ratio for normal-sized text.
const AAA_NORMAL_TEXT_RATIO: f64 = 7.0;

/// The share of the text colour `ink` to mix into the state colour `state` so that text in it
/// reads on each of `grounds`.
#[must_use]
pub fn state_text_share(state: [u8; 3], ink: [u8; 3], grounds: &[[u8; 3]]) -> f64 {
    least_share(|share| {
        grounds.iter().all(|&ground| {
            let seen = drawn(ink, state, share);
            contrast_ratio(seen, ground.map(f64::from)) >= AA_NORMAL_TEXT_RATIO
        })
    })
}

/// `over` laid on `under` with the alpha `share`, as it is drawn: an alpha of 8 bits and pixels
/// of 8 bits, both taken towards `under`.
fn drawn(over: [u8; 3], under: [u8; 3], share: f64) -> [f64; 3] {
    let alpha = (share * 255.0).floor() / 255.0;
    std::array::from_fn(|channel| {
        let under = f64::from(under[channel]);
        under + ((f64::from(over[channel]) - under) * alpha).trunc()
    })
}

/// The least whole percent that `reads` accepts, or all of it where none does.
fn least_share(reads: impl Fn(f64) -> bool) -> f64 {
    (0..100)
        .map(|percent| f64::from(percent) / 100.0)
        .find(|&share| reads(share))
        .unwrap_or(1.0)
}

/// The least share of the text colour `ink` that secondary text keeps. A palette of high
/// contrast (`ink` on `window`) keeps 7:1 on `window` and on each of the other `grounds` it is
/// drawn on, so the share is the least that does so; any other palette asks for none.
#[must_use]
pub fn secondary_text_floor(ink: [u8; 3], window: [u8; 3], grounds: &[[u8; 3]]) -> f64 {
    if contrast_ratio(ink.map(f64::from), window.map(f64::from)) < HIGH_CONTRAST_PALETTE_RATIO {
        return 0.0;
    }
    least_share(|share| {
        std::iter::once(&window).chain(grounds).all(|&ground| {
            let seen = drawn(ink, ground, share);
            contrast_ratio(seen, ground.map(f64::from)) >= AAA_NORMAL_TEXT_RATIO
        })
    })
}

/// Relative luminance of an opaque sRGB colour.
///
/// The linearisation threshold is 0.04045, as in sRGB (IEC 61966-2-1) and
/// WCAG 2.2; WCAG 2.0 printed 0.03928.
#[must_use]
pub fn relative_luminance([red, green, blue]: [f64; 3]) -> f64 {
    let linear = |channel: f64| {
        let c = channel / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

/// Contrast ratio between two opaque sRGB colours, `1.0..=21.0`.
#[must_use]
pub fn contrast_ratio(first: [f64; 3], second: [f64; 3]) -> f64 {
    let (a, b) = (relative_luminance(first), relative_luminance(second));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Contrast ratio between two semantic [`Color`] roles resolved through `palette` for `scheme`.
#[must_use]
pub fn role_contrast(
    palette: &dyn ThemePalette,
    scheme: ColorScheme,
    foreground: Color,
    background: Color,
) -> f64 {
    let fg = palette.color(foreground, scheme);
    let bg = palette.color(background, scheme);
    contrast_ratio(
        [f64::from(fg.red), f64::from(fg.green), f64::from(fg.blue)],
        [f64::from(bg.red), f64::from(bg.green), f64::from(bg.blue)],
    )
}

/// Contrast of theme text on the navigation wash: `text_percent` of the text colour over the sidebar.
///
/// The selected section row keeps the theme foreground on that wash. Solid accent behind the
/// same text misses 4.5:1.
#[must_use]
pub fn navigation_text_contrast(
    palette: &dyn ThemePalette,
    scheme: ColorScheme,
    text_percent: u8,
) -> f64 {
    let text = palette.color(Color::Text, scheme);
    let side = palette.color(Color::Sidebar, scheme);
    let percent = u32::from(text_percent.min(100));
    let mix = |text_channel: u8, side_channel: u8| {
        f64::from(
            (u32::from(text_channel) * percent + u32::from(side_channel) * (100 - percent) + 50)
                / 100,
        )
    };
    contrast_ratio(
        [
            f64::from(text.red),
            f64::from(text.green),
            f64::from(text.blue),
        ],
        [
            mix(text.red, side.red),
            mix(text.green, side.green),
            mix(text.blue, side.blue),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::{AA_NORMAL_TEXT_RATIO, contrast_ratio, navigation_text_contrast, role_contrast};
    use crate::toolkit::names::{Color, ColorScheme, DefaultThemePalette};

    #[test]
    fn black_on_white_is_twenty_one_to_one() {
        let ratio = contrast_ratio([0.0; 3], [255.0; 3]);
        assert!((ratio - 21.0).abs() < 1e-9, "{ratio}");
    }

    #[test]
    fn selected_row_meets_wcag_aa_in_light_and_dark() {
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            for percent in [12, 15] {
                let ratio = navigation_text_contrast(&DefaultThemePalette, scheme, percent);
                assert!(
                    ratio >= AA_NORMAL_TEXT_RATIO,
                    "{scheme:?} text on a {percent}% wash is {ratio:.2}:1"
                );
            }
        }
    }

    #[test]
    fn the_selected_row_keeps_the_theme_foreground() {
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            let on_accent =
                role_contrast(&DefaultThemePalette, scheme, Color::Text, Color::Selection);
            assert!(
                on_accent < AA_NORMAL_TEXT_RATIO,
                "{scheme:?} theme text on solid accent is {on_accent:.2}:1, so the row must not use it"
            );
            let wash = navigation_text_contrast(&DefaultThemePalette, scheme, 12);
            assert!(wash >= AA_NORMAL_TEXT_RATIO, "{scheme:?} {wash:.2}:1");
        }
    }
}
