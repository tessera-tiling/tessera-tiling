// SPDX-License-Identifier: GPL-3.0-or-later
//! The colours of the card: of the roles the core names, or of the contrast theme in use.

use std::rc::Rc;

use tessera_i18n::{Localizer, TextDirection};
use tessera_ui::Design;
use tessera_ui::hud::{HUD_CARD, HudColor};
use tessera_ui::preview::artwork::SymbolPictureContext;
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::TreeNode;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::layout::Rect;
use tessera_ui::toolkit::names::{Color as Role, ColorScheme, ColorSpec, ThemePalette};
use tessera_ui_tables::windows::{ContrastTheme, Win32Translation};
use windows_reactor::Color;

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
        Win32Translation::role(spec.role, tessera_ui::hud::HUD_SCHEME == ColorScheme::Dark),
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

/// The colours the core reads for the symbols of the card.
struct CardPalette(Option<ContrastTheme>);

impl ThemePalette for CardPalette {
    fn color(&self, role: Role, scheme: ColorScheme) -> HudColor {
        let bgr = match self.0 {
            None => Win32Translation::role(role, scheme.is_dark()),
            Some(theme) if role == HUD_CARD.background.role => theme.fill(ColorSpec::role(role)),
            Some(theme) => theme.ink(role),
        };
        of_bgr(bgr, 100)
    }
}

/// The sign the core draws for the symbol of `title`, at the scale of a monitor of `dpi`.
pub(super) fn sign_picture(
    title: &TreeNode,
    drawn: &DrawnValues,
    localizer: &Localizer,
    contrast: Option<ContrastTheme>,
    dpi: u32,
) -> Option<Thumbnail> {
    let mut node = ResolvedNode::of(
        title,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        }),
        localizer,
        Rc::new(*drawn),
    );
    node.surface_color = drawn.hud.background;
    let context = SymbolPictureContext::of(
        &node,
        &CardPalette(contrast),
        picture_scheme(contrast),
        contrast.is_some(),
        Design::Windows,
        localizer.text_direction() == TextDirection::Rtl,
        f64::from(dpi) / 96.0,
        &Win32Translation,
    );
    node.symbol_picture(context)?.raster()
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
        use super::{ColorScheme, ground, hud_color, ink, of_bgr, picture_scheme};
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

        assert_eq!(
            ground(normal.background, None),
            hud_color(normal.background)
        );
        assert_eq!(ink(normal.detail, None), hud_color(normal.detail));
        assert_eq!(picture_scheme(None), ColorScheme::Dark);
    }

    #[test]
    fn a_warning_and_a_failure_show_the_approved_sign_at_the_scale_of_the_monitor() {
        use super::{DrawnValues, Localizer, TreeNode, sign_picture};
        use tessera_ui::preview::artwork::{Artwork, Playback};
        use tessera_ui::toolkit::component::{Level, NodeKind, Symbol};
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::toolkit::names::DrawnText;
        let drawn = DrawnValues::DEFAULT;
        let localizer = Localizer::with_locale("en");
        let theme = tessera_ui_tables::windows::ContrastTheme {
            window: 0x00FF_FFFF,
            window_text: 0,
            highlight: 0x0075_2D10,
            highlight_text: 0x00FF_FFFF,
            gray_text: 0x0000_7F00,
        };
        for (level, name) in [
            (Level::Warning, "hud-warning"),
            (Level::Failure, "hud-error"),
        ] {
            let title = TreeNode::new(NodeId::root(Surface::Hud).child("title"), NodeKind::Info)
                .with_drawn_text(DrawnText::HudTitle)
                .with_symbol(Symbol::Level(level));
            for dpi in [96, 192] {
                let side = drawn.hud.sign * dpi / 96;
                let approved = Artwork::Status(name)
                    .frame(true, None, None, Playback::Still)
                    .and_then(|frame| frame.raster(side, side))
                    .expect("the approved sign");
                let sign = sign_picture(&title, &drawn, &localizer, None, dpi).expect("a sign");
                assert_eq!(sign.rgba, approved.rgba, "{name} at {dpi} dpi");
                let contrast = sign_picture(&title, &drawn, &localizer, Some(theme), dpi);
                assert_ne!(contrast.expect("a sign").rgba, approved.rgba, "{name}");
            }
        }
    }
}
