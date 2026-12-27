// SPDX-License-Identifier: GPL-3.0-or-later
//! The colours of the card: of the roles the core names, or of the contrast theme in use.

use tessera_ui::hud::{HudCard, HudColor};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::names::{Color as Role, ColorScheme, ColorSpec};
use tessera_ui_tables::windows::ContrastTheme;
use windows_reactor::Color;

use crate::render::sign_svg;

/// The appearance the miniature is drawn for: dark, like the card, or that of the window colour of
/// the contrast theme.
pub(super) fn picture_scheme(contrast: Option<ContrastTheme>) -> ColorScheme {
    tessera_ui::hud::hud_picture_scheme(contrast.map(ContrastTheme::is_dark))
}

/// The colour a role of the card names, in the HUD's dark palette.
fn hud_color(spec: ColorSpec) -> HudColor {
    if !matches!(
        spec.role,
        Role::Overlay
            | Role::OnOverlay
            | Role::OverlayAccent
            | Role::Accent
            | Role::Warning
            | Role::Danger
    ) {
        unreachable!("the HUD does not name {:?}", spec.role);
    }
    of_bgr(
        tessera_ui_tables::windows::Win32Translation::role(
            spec.role,
            tessera_ui::hud::HUD_SCHEME == ColorScheme::Dark,
        ),
        spec.alpha,
    )
}

/// `bgr` as Windows writes a colour (`0x00BBGGRR`), at `alpha_percent`.
const fn of_bgr(bgr: u32, alpha_percent: u8) -> HudColor {
    HudColor {
        red: (bgr & 0xff) as u8,
        green: (bgr >> 8 & 0xff) as u8,
        blue: (bgr >> 16 & 0xff) as u8,
        alpha_percent,
    }
}

/// The colour of a text or a line of the card. A contrast theme gives its own, whole: the person
/// chose it.
pub(super) fn ink(spec: ColorSpec, contrast: Option<ContrastTheme>) -> HudColor {
    contrast.map_or_else(
        || hud_color(spec),
        |theme| of_bgr(theme.ink(spec.role), 100),
    )
}

/// The colour of the ground of the card, from the contrast theme like [`ink`].
pub(super) fn ground(spec: ColorSpec, contrast: Option<ContrastTheme>) -> HudColor {
    contrast.map_or_else(|| hud_color(spec), |theme| of_bgr(theme.fill(spec), 100))
}

/// The sign of `level`, in the colours the card has now.
pub(super) fn sign_picture(
    level: Level,
    card: &HudCard,
    contrast: Option<ContrastTheme>,
) -> String {
    sign_svg(card, level, &|spec| {
        if spec.role == card.background.role {
            ground(spec, contrast)
        } else {
            ink(spec, contrast)
        }
    })
}

pub(super) fn brush(color: HudColor) -> Color {
    let alpha = (u32::from(color.alpha_percent.min(100)) * 255 + 50) / 100;
    Color::argb(alpha as u8, color.red, color.green, color.blue)
}

#[cfg(test)]
mod tests {
    /// A theme with a white window: its colours stand in no table of Tessera.
    #[test]
    fn a_contrast_theme_gives_the_card_its_colours() {
        use super::{ColorScheme, Level, ground, hud_color, ink, of_bgr, picture_scheme};
        let theme = tessera_ui_tables::windows::ContrastTheme {
            window: 0x00FA_FFFF,
            window_text: 0x0003_0201,
            highlight: 0x0075_2D10,
            highlight_text: 0x00FF_FFFE,
            gray_text: 0x0000_7F00,
        };
        let normal = tessera_ui::hud::HUD_CARD;
        let card = normal.with_more_contrast();
        assert_eq!(
            ground(card.background, Some(theme)),
            of_bgr(theme.window, 100)
        );
        for spec in [card.text, card.detail] {
            assert_eq!(ink(spec, Some(theme)), of_bgr(theme.window_text, 100));
        }
        assert_eq!(picture_scheme(Some(theme)), ColorScheme::Light);
        for (level, own) in [
            (Level::Warning, "rgb(252,225,0)"),
            (Level::Failure, "rgb(255,153,164)"),
        ] {
            assert!(super::sign_picture(level, &normal, None).contains(own));
            let sign = super::sign_picture(level, &card, Some(theme));
            assert!(sign.contains("rgb(1,2,3)") && sign.contains("rgb(255,255,250)"));
        }

        assert_eq!(
            ground(normal.background, None),
            hud_color(normal.background)
        );
        assert_eq!(ink(normal.detail, None), hud_color(normal.detail));
        assert_eq!(picture_scheme(None), ColorScheme::Dark);
    }
}
