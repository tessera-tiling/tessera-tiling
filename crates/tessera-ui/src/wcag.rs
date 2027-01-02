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
    least_share(Color::Text, ink, Some(state), grounds.iter())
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

/// The least share of `ink` with which `role` has its required contrast on every ground.
fn least_share<'a>(
    role: Color,
    ink: [u8; 3],
    under: Option<[u8; 3]>,
    grounds: impl Iterator<Item = &'a [u8; 3]> + Clone,
) -> f64 {
    minimum_contrast(role, true).map_or(0.0, |ratio| share_reaching(ratio, ink, under, grounds))
}

/// The least share of `ink` that has the contrast `ratio` on every ground.
fn share_reaching<'a>(
    ratio: f64,
    ink: [u8; 3],
    under: Option<[u8; 3]>,
    grounds: impl Iterator<Item = &'a [u8; 3]> + Clone,
) -> f64 {
    (0..100)
        .map(|percent| f64::from(percent) / 100.0)
        .find(|&share| {
            grounds.clone().all(|&ground| {
                contrast_ratio(
                    drawn(ink, under.unwrap_or(ground), share),
                    ground.map(f64::from),
                ) >= ratio
            })
        })
        .unwrap_or(1.0)
}

/// Whether a person asks for more contrast or `text` on `window` is a palette of high contrast.
fn high_contrast(text: [u8; 3], window: [u8; 3], asked: bool) -> bool {
    asked
        || contrast_ratio(text.map(f64::from), window.map(f64::from)) >= HIGH_CONTRAST_PALETTE_RATIO
}

/// The grounds that text stands on: `window`, `card`, `inset`, and the tint of `accent` that a
/// selected row lays with the share `selection` on the window and on the card.
#[must_use]
pub fn text_grounds(
    window: [u8; 3],
    card: [u8; 3],
    inset: [u8; 3],
    accent: [u8; 3],
    selection: f64,
) -> [[u8; 3]; 5] {
    let selected = |ground| composite(accent, ground, selection);
    [window, card, inset, selected(window), selected(card)]
}

/// The secondary ink `muted` of a theme, readable on every surface in `grounds`.
/// The theme's `text` on `window` tells a palette of high contrast, which holds 7:1.
#[must_use]
pub fn secondary_text_ink(
    muted: [u8; 3],
    text: [u8; 3],
    window: [u8; 3],
    grounds: &[[u8; 3]],
    asked: bool,
) -> [u8; 3] {
    readable(
        Color::SecondaryText,
        muted,
        grounds,
        high_contrast(text, window, asked),
    )
}

/// The share of the text colour `text` that is as strong on `window` as the secondary `ink`: the
/// opacity of a muted icon, which is drawn in the text colour.
#[must_use]
pub fn secondary_text_share(ink: [u8; 3], text: [u8; 3], window: [u8; 3]) -> f64 {
    let ratio = contrast_ratio(ink.map(f64::from), window.map(f64::from));
    share_reaching(ratio, text, None, std::iter::once(&window))
}

/// The least share of the text colour `ink` that secondary text keeps. A person who asks for
/// more contrast, or a palette of high contrast (`ink` on `window`), keeps 7:1 on `window` and on
/// each of the other `grounds` it is drawn on, so the share is the least that does so; any other
/// palette asks for none.
#[must_use]
pub fn secondary_text_floor(
    ink: [u8; 3],
    window: [u8; 3],
    grounds: &[[u8; 3]],
    asked: bool,
) -> f64 {
    if !high_contrast(ink, window, asked) {
        return 0.0;
    }
    least_share(
        Color::SecondaryText,
        ink,
        None,
        std::iter::once(&window).chain(grounds),
    )
}

/// The least share of the text colour `ink` that an outline on `ground` keeps when a person asks
/// for more contrast or `frame`, the share of the desktop's frames in a palette of high
/// contrast, is not zero: 3:1, and never less than `frame`. Otherwise none. The outline paints on
/// the cards, the insets and the selection tints too, so the share keeps the ratio on every
/// `grounds` it is read on.
#[must_use]
pub fn outline_floor(
    ink: [u8; 3],
    ground: [u8; 3],
    grounds: &[[u8; 3]],
    asked: bool,
    frame: f64,
) -> f64 {
    if asked || frame > 0.0 {
        frame.max(least_share(
            Color::Outline,
            ink,
            None,
            std::iter::once(&ground).chain(grounds),
        ))
    } else {
        0.0
    }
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

/// Move only failing ink toward black or white. Search the rounded sRGB
/// channels so a colour just below the threshold needs no full shade step.
/// When neither end fits every ground, take the ink with the best worst case.
pub(crate) fn adjust(ink: [u8; 3], grounds: &[[u8; 3]], ratio: f64, light_ink: bool) -> [u8; 3] {
    const SCALE: u32 = 65_536;
    let fits = |candidate: [u8; 3]| {
        grounds
            .iter()
            .all(|ground| contrast_ratio(candidate.map(f64::from), ground.map(f64::from)) >= ratio)
    };
    if fits(ink) {
        return ink;
    }
    let mut end = if light_ink { 255 } else { 0 };
    if !fits([end; 3]) {
        end = 255 - end;
        if !fits([end; 3]) {
            return crate::accent::ink::best_mixed_ink(ink, grounds);
        }
    }
    let mix = |share| {
        ink.map(|v| {
            ((u32::from(v) * (SCALE - share) + u32::from(end) * share + SCALE / 2) / SCALE) as u8
        })
    };
    let (mut low, mut high) = (0, SCALE);
    while low + 1 < high {
        let mid = (low + high) / 2;
        if fits(mix(mid)) {
            high = mid;
        } else {
            low = mid;
        }
    }
    mix(high)
}

/// Composite a native label over its actual ground before measuring contrast.
#[must_use]
pub fn composite(ink: [u8; 3], ground: [u8; 3], opacity: f64) -> [u8; 3] {
    std::array::from_fn(|i| {
        (f64::from(ink[i]) * opacity + f64::from(ground[i]) * (1.0 - opacity)).round() as u8
    })
}

/// Resolve foreground roles against the surfaces on which the provider paints them.
#[must_use]
pub fn readable(role: Color, ink: [u8; 3], grounds: &[[u8; 3]], high: bool) -> [u8; 3] {
    let Some(ratio) = minimum_contrast(role, high) else {
        return ink;
    };
    let light_ink = grounds
        .first()
        .is_some_and(|&g| crate::accent::on_accent(g) == [255; 3]);
    adjust(ink, grounds, ratio, light_ink)
}

/// Minimum contrast for foreground ink. Decorative lines and disabled text keep their
/// original paint in ordinary schemes. Focus and state marks always need 3:1.
#[must_use]
pub fn minimum_contrast(role: Color, high: bool) -> Option<f64> {
    match role {
        Color::Outline | Color::Separator | Color::DisabledText if !high => None,
        Color::SecondaryText if high => Some(AAA_NORMAL_TEXT_RATIO),
        Color::Outline | Color::Separator | Color::Focus | Color::Success => Some(3.0),
        _ => Some(AA_NORMAL_TEXT_RATIO),
    }
}

/// Native palette used to paint the preferences surface.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PreferencesPalette {
    Windows,
    Iced,
}

impl PreferencesPalette {
    /// Resolve a foreground against the backgrounds the preferences painter may put it on.
    /// The lookup supplies the colour the native palette paints for each requested role.
    #[must_use]
    pub fn ink(
        self,
        role: Color,
        ink: [u8; 3],
        high: bool,
        mut background: impl FnMut(Color) -> [u8; 3],
    ) -> [u8; 3] {
        match self {
            Self::Windows => theme_ink(
                role,
                ink,
                &[Color::Card, Color::WindowBackground, Color::Sidebar].map(background),
                high,
            ),
            Self::Iced => theme_ink(
                role,
                ink,
                &[background(Color::Card), background(Color::WindowBackground)],
                high,
            ),
        }
    }
}

/// Apply contrast to theme foregrounds only. Fills and paired accent roles
/// must retain the colours used to resolve their own labels.
#[must_use]
fn theme_ink(role: Color, ink: [u8; 3], grounds: &[[u8; 3]], high: bool) -> [u8; 3] {
    match role {
        Color::SecondaryText
        | Color::DisabledText
        | Color::Outline
        | Color::Separator
        | Color::Focus => readable(role, ink, grounds, high),
        _ => ink,
    }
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
    use super::{
        AA_NORMAL_TEXT_RATIO, contrast_ratio, navigation_text_contrast, readable, role_contrast,
    };
    use crate::toolkit::names::{Color, ColorScheme, DefaultThemePalette};

    /// A light theme under a dark scheme mixes both kinds of ground, and no ink reads on all.
    #[test]
    fn text_on_mixed_grounds_never_ends_at_the_worse_extreme() {
        let dark = [30; 3];
        let light = [250; 3];
        for grounds in [
            [light, dark, light],
            [dark, light, dark],
            [light, light, dark],
        ] {
            let worst = |ink: [u8; 3]| {
                grounds
                    .map(|ground| contrast_ratio(ink.map(f64::from), ground.map(f64::from)))
                    .into_iter()
                    .fold(f64::INFINITY, f64::min)
            };
            for high in [false, true] {
                for ink in [[40; 3], [120; 3], [230; 3]] {
                    let read = readable(Color::SecondaryText, ink, &grounds, high);
                    for grey in 0..=255 {
                        assert!(
                            worst(read) >= worst([grey; 3]),
                            "{read:?} from {ink:?} on {grounds:?} loses to grey {grey}, high={high}"
                        );
                    }
                }
            }
        }
    }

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

#[cfg(test)]
mod preferences;
