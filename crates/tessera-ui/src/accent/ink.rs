// SPDX-License-Identifier: GPL-3.0-or-later
use super::{PREFERENCES_ACCENT_TINT_PERCENT, f, mix, shade};
use crate::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio, relative_luminance};

pub(super) fn resolve(
    accent: [u8; 3],
    dark: bool,
    plain: [[u8; 3]; 3],
    picked: [u8; 3],
) -> [u8; 3] {
    let [window, card, sidebar] = plain;
    let tint = |ground| mix(ground, accent, PREFERENCES_ACCENT_TINT_PERCENT);
    let grounds = [
        window,
        card,
        sidebar,
        tint(window),
        tint(card),
        tint(sidebar),
    ];
    let target = if dark { 255 } else { 0 };
    for target in [target, 255 - target] {
        for step in 0..=20 {
            let ink = shade(accent, target, step);
            if grounds
                .iter()
                .chain(std::iter::once(&picked))
                .all(|ground| contrast_ratio(f(ink), f(*ground)) >= AA_NORMAL_TEXT_RATIO)
            {
                return ink;
            }
        }
    }
    best_mixed_ink(accent, &grounds)
}

/// The ink whose worst contrast on `grounds` is the best, from every grey and every shade of `ink`.
pub(crate) fn best_mixed_ink(ink: [u8; 3], grounds: &[[u8; 3]]) -> [u8; 3] {
    let grounds: Vec<_> = grounds
        .iter()
        .map(|&ground| relative_luminance(f(ground)) + 0.05)
        .collect();
    let worst = |ink| {
        let luma = relative_luminance(f(ink)) + 0.05;
        grounds
            .iter()
            .map(|&ground| luma.max(ground) / luma.min(ground))
            .fold(f64::INFINITY, f64::min)
    };
    // Mixed light and dark grounds can need an ink between the two extremes.
    (0..=255)
        .map(|grey| [grey; 3])
        .chain(
            [0, 255]
                .into_iter()
                .flat_map(|target| (0..=20).map(move |step| shade(ink, target, step))),
        )
        .map(|ink| (worst(ink), ink))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .expect("the candidate set includes black and white")
        .1
}

impl super::AccentPaint {
    /// The outline of a chosen permission level: the accent of text, at least 3:1 on each of the
    /// `trays` the level can stand on. The fill alone does not stand out from a dark tray.
    #[must_use]
    pub fn level_outline(self, trays: &[[u8; 3]]) -> [u8; 3] {
        super::legible(self.text(), trays, self.scheme, super::ACCENT_MIN_CONTRAST)
    }

    /// [`Self::level_outline`] on the window, the card and the control ground of this paint. The
    /// fill of a `system` pair wins, as in [`Self::action_with_system`].
    #[must_use]
    pub fn level_edge(self, system: Option<([u8; 3], [u8; 3])>) -> [u8; 3] {
        system.map_or_else(
            || self.level_outline(&self.level_grounds()),
            |(fill, _)| fill,
        )
    }

    /// [`Self::level_edge`] on a desktop that asks for more contrast and may keep a common palette:
    /// the fill of its `pair` is shaded until it stands out.
    #[must_use]
    pub fn level_edge_in_palette(self, pair: Option<([u8; 3], [u8; 3])>) -> [u8; 3] {
        self.level_edge(pair.map(|(fill, ink)| {
            let grounds = self.level_grounds();
            let fill = super::legible(fill, &grounds, self.scheme, super::ACCENT_MIN_CONTRAST);
            (fill, ink)
        }))
    }

    fn level_grounds(self) -> [[u8; 3]; 3] {
        let [window, card, _] = self.preference_grounds.unwrap_or([self.ground; 3]);
        [window, card, self.ground]
    }
}

impl super::AccentPalette<'_> {
    pub(crate) fn layout_card_fill(&self) -> [u8; 3] {
        layout_card_fill(self.accent)
    }
}

/// The layout thumbnail's main tile against its wash over the lightest desktop.
#[must_use]
pub fn layout_card_fill(raw: [u8; 3]) -> [u8; 3] {
    use crate::hud::{HUD_CARD, HUD_SCHEME};
    use crate::toolkit::names::{ColorSpec, DefaultThemePalette};

    let ground = |spec: ColorSpec, beneath| {
        let color = spec.resolve_with(&DefaultThemePalette, HUD_SCHEME);
        crate::wcag::composite(
            [color.red, color.green, color.blue],
            beneath,
            f64::from(color.alpha_percent) / 100.0,
        )
    };
    let backdrop = ground(
        HUD_CARD.thumbnail_background,
        ground(HUD_CARD.background, [255; 3]),
    );
    super::legible_accent(raw, &[backdrop], HUD_SCHEME)
}
