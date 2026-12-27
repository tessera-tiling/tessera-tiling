// SPDX-License-Identifier: GPL-3.0-or-later
//! The color names, specs, mixes, schemes, palettes and tints.

/// A system colour role (E1): the adapter only translates it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Color {
    /// Behind a window.
    WindowBackground,
    /// Primary text.
    Text,
    /// Secondary text.
    SecondaryText,
    /// A low-emphasis outline.
    Outline,
    /// A divider line.
    Separator,
    /// The accent.
    Accent,
    /// A destructive or failed state.
    Danger,
    /// Text and symbols laid over a fill of the accent.
    OnAccent,
    /// The fill of a field the reader types or reads code in.
    Field,
    /// The fill of a card that rests on the page.
    Card,
    /// The fill of the sidebar.
    Sidebar,
    /// The fill of an inset well, distinct from the page.
    Inset,
    /// The fill of a selected row.
    Selection,
    /// Text and symbols laid over a fill of [`Self::Selection`].
    OnSelection,
    /// The fill of a control surface, distinct from the card where the toolkit draws one.
    Surface,
    /// The fill of a row under the pointer.
    Hover,
    /// The ring that marks the control with the keyboard focus.
    Focus,
    /// Text of a control that cannot be used.
    DisabledText,
    /// A state that went well.
    Success,
    /// A state that needs care but did not fail.
    Warning,
    /// Text and symbols laid over a fill of [`Self::Danger`].
    OnDanger,
    /// The fill of a layer above the page: the toast and the HUD card.
    Overlay,
    /// Text and symbols laid over [`Self::Overlay`].
    OnOverlay,
    /// The accent of the layer above the page: the tiles of the HUD card.
    OverlayAccent,
    /// The fill of a toast (`.toast`): the same in both schemes.
    ToastFill,
    /// The fill of a toast that tells a failure (`.toast.error`): the same in both schemes.
    ToastErrorFill,
    /// The fill of a toast (`.app-notification`, `$osd_bg_color`): the same in both schemes;
    /// the style lays it at four fifths of its strength.
    ToastOsdFill,
}

impl Color {
    /// Dark card colour used by the plain look.
    pub const GREYBIRD_DARK_CARD: [u8; 3] = [0x2d, 0x2e, 0x30];

    /// The sRGB value of a role in the light or the dark scheme, for what cannot name a theme
    /// colour (the cairo drawing, the opaque HUD window): the one table every provider reads.
    pub const fn srgb(self, dark: bool) -> [u8; 3] {
        match (self, dark) {
            (Color::WindowBackground, false) => [0xfa, 0xfa, 0xfa],
            (Color::WindowBackground, true) => [0x24, 0x24, 0x24],
            (Color::Text, false) => [0x1f, 0x1f, 0x1f],
            (Color::Text, true) => [0xff, 0xff, 0xff],
            (Color::OnAccent, false) => [0xff, 0xff, 0xff],
            (Color::OnAccent, true) => [0x00, 0x00, 0x00],
            (Color::OnDanger, _) => [0xff, 0xff, 0xff],
            (Color::OnSelection, false) => [0xff, 0xff, 0xff],
            (Color::OnSelection, true) => [0x00, 0x00, 0x00],
            (Color::OnOverlay, _) => [0xff, 0xff, 0xff],
            (Color::OverlayAccent, dark) => Color::Accent.srgb(dark),
            (Color::SecondaryText | Color::DisabledText, false) => [0x77, 0x77, 0x77],
            (Color::SecondaryText | Color::DisabledText, true) => [0x9a, 0x9a, 0x9a],
            (Color::Outline | Color::Separator, false) => [0xd5, 0xd5, 0xd5],
            (Color::Outline | Color::Separator, true) => [0x3d, 0x3d, 0x3d],
            (Color::Accent | Color::Focus | Color::Selection, false) => [0x1d, 0x6c, 0xd2],
            (Color::Accent | Color::Focus | Color::Selection, true) => [0x78, 0xae, 0xed],
            (Color::Danger, false) => [0xb3, 0x26, 0x1e],
            (Color::Danger, true) => [0xff, 0xb4, 0xab],
            (Color::Field | Color::Card, false) => [0xff, 0xff, 0xff],
            (Color::Field | Color::Card, true) => [0x30, 0x30, 0x30],
            (Color::Sidebar, false) => [0xeb, 0xeb, 0xeb],
            (Color::Sidebar, true) => [0x30, 0x30, 0x30],
            (Color::Surface, false) => [0xf5, 0xf5, 0xf5],
            (Color::Surface, true) => [0x2d, 0x2d, 0x2d],
            (Color::Inset | Color::Hover, false) => [0xf0, 0xf0, 0xf0],
            (Color::Inset | Color::Hover, true) => [0x3a, 0x3a, 0x3a],
            (Color::Success, false) => [0x26, 0xa2, 0x69],
            (Color::Success, true) => [0x8f, 0xf0, 0xa4],
            (Color::Warning, false) => [0xac, 0x7b, 0x08],
            (Color::Warning, true) => [0xf8, 0xe4, 0x5c],
            (Color::Overlay, _) => [0x1c, 0x1c, 0x1f],
            (Color::ToastFill, _) => [0x26, 0x26, 0x2b],
            (Color::ToastErrorFill, _) => [0x5c, 0x1f, 0x1b],
            (Color::ToastOsdFill, _) => [0x22, 0x22, 0x22],
        }
    }

    /// Every name, in declaration order.
    pub const ALL: &'static [Self] = &[
        Self::WindowBackground,
        Self::Text,
        Self::SecondaryText,
        Self::Outline,
        Self::Separator,
        Self::Accent,
        Self::Danger,
        Self::OnAccent,
        Self::Field,
        Self::Card,
        Self::Sidebar,
        Self::Inset,
        Self::Selection,
        Self::OnSelection,
        Self::Surface,
        Self::Hover,
        Self::Focus,
        Self::DisabledText,
        Self::Success,
        Self::Warning,
        Self::OnDanger,
        Self::Overlay,
        Self::OnOverlay,
        Self::OverlayAccent,
        Self::ToastFill,
        Self::ToastErrorFill,
        Self::ToastOsdFill,
    ];
}

impl Color {
    /// Share of the text colour kept by muted roles: secondary text 66%, the least that reads at 4.5:1 on every surface, outline 12%, divider
    /// 15%, disabled text 50%, hover wash 7% and inset wash 5%. `None` for a role that is a
    /// colour of its own.
    #[must_use]
    pub const fn emphasis_percent(self) -> Option<u8> {
        match self {
            Self::SecondaryText => Some(66),
            Self::Outline => Some(12),
            Self::Separator => Some(15),
            Self::DisabledText => Some(50),
            Self::Hover => Some(7),
            Self::Inset => Some(5),
            _ => None,
        }
    }

    /// Share of the accent colour a selection wash keeps: 15%. `None` for any other role.
    #[must_use]
    pub const fn accent_wash_percent(self) -> Option<u8> {
        match self {
            Self::Selection => Some(15),
            _ => None,
        }
    }
}

/// A colour a design block asks for: a [`Color`] role, at a share of its opacity, optionally
/// mixed with a second role. It carries no number of its own: the provider resolves the role in
/// the theme (E1) and applies the alpha and the mix.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorSpec {
    /// The role.
    pub role: Color,
    /// How opaque the role is, in percent (100 is the role as it is).
    pub alpha: u8,
    /// A second role the first one is mixed toward, if any.
    pub mix: Option<ColorMix>,
}

/// The second role of a [`ColorSpec`] and how far the first one moves toward it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ColorMix {
    /// The role mixed in.
    pub with: Color,
    /// How much of it, in percent (0 is none, 100 is all of it).
    pub percent: u8,
}

/// Light or dark color scheme for resolving semantic theme roles.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ColorScheme {
    Light,
    Dark,
}

impl ColorScheme {
    /// Returns `true` when the scheme is [`Self::Dark`].
    #[must_use]
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

/// Resolves semantic [`Color`] roles for a [`ColorScheme`] into concrete sRGB colors.
///
/// Providers backed by a native toolkit theme (GTK, Adwaita, Qt, WinUI, AppKit)
/// implement this trait; tests and headless surfaces can use [`DefaultThemePalette`].
pub trait ThemePalette {
    /// Resolves `role` for `scheme` as an opaque [`crate::hud::HudColor`].
    fn color(&self, role: Color, scheme: ColorScheme) -> crate::hud::HudColor;
}

/// Default palette backed by the built-in semantic color table in [`Color::srgb`].
#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultThemePalette;

impl ThemePalette for DefaultThemePalette {
    fn color(&self, role: Color, scheme: ColorScheme) -> crate::hud::HudColor {
        let [red, green, blue] = role.srgb(scheme.is_dark());
        crate::hud::HudColor {
            red,
            green,
            blue,
            alpha_percent: 100,
        }
    }
}

struct LivePalette<'a>(crate::accent::AccentPalette<'a>);

impl ThemePalette for LivePalette<'_> {
    fn color(&self, role: Color, scheme: ColorScheme) -> crate::hud::HudColor {
        let [red, green, blue] = match role {
            Color::Selection => self.0.labelled().0,
            Color::OnSelection => self.0.labelled().1,
            Color::OverlayAccent => {
                let mark = self.0.color(Color::Accent, scheme);
                crate::accent::accent_fill([mark.red, mark.green, mark.blue]).0
            }
            _ => return self.0.color(role, scheme),
        };
        crate::hud::HudColor {
            red,
            green,
            blue,
            alpha_percent: 100,
        }
    }
}

impl ColorSpec {
    /// The spec as sRGB and an opacity in percent: the mix and the alpha applied.
    pub fn resolve(self, dark: bool) -> crate::hud::HudColor {
        let scheme = if dark {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        };
        let Some(accent) = crate::accent::raw_accent_in_force(dark) else {
            return self.resolve_with(&DefaultThemePalette, scheme);
        };
        let palette = crate::accent::AccentPalette::new(&DefaultThemePalette, accent);
        self.resolve_with(&LivePalette(palette), scheme)
    }

    /// Resolves this spec using an explicit [`ThemePalette`] and [`ColorScheme`].
    pub fn resolve_with(
        self,
        palette: &dyn ThemePalette,
        scheme: ColorScheme,
    ) -> crate::hud::HudColor {
        let base = palette.color(self.role, scheme);
        let mut channels = [base.red, base.green, base.blue];
        if let Some(mix) = self.mix {
            let with = palette.color(mix.with, scheme);
            let other_channels = [with.red, with.green, with.blue];
            let percent = u32::from(mix.percent.min(100));
            for (channel, other) in channels.iter_mut().zip(other_channels) {
                *channel =
                    ((u32::from(*channel) * (100 - percent) + u32::from(other) * percent + 50)
                        / 100) as u8;
            }
        }
        crate::hud::HudColor {
            red: channels[0],
            green: channels[1],
            blue: channels[2],
            alpha_percent: self.alpha,
        }
    }

    /// The role as it is.
    pub const fn role(role: Color) -> Self {
        Self {
            role,
            alpha: 100,
            mix: None,
        }
    }

    /// The same colour at `percent` of its opacity.
    pub const fn alpha(self, percent: u8) -> Self {
        Self {
            alpha: percent,
            ..self
        }
    }

    /// The same colour moved `percent` of the way toward the role `with`.
    pub const fn mixed(self, with: Color, percent: u8) -> Self {
        Self {
            mix: Some(ColorMix { with, percent }),
            ..self
        }
    }
}

/// A system colour role at a share of its strength: the fill of a control that is on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tint {
    pub color: Color,
    /// How much of the colour shows, in percent.
    pub percent: u8,
}

impl Tint {
    /// The on chip's selected fill: accent at one quarter strength.
    pub const CHIP_ON_FILL: Self = Self {
        color: Color::Accent,
        percent: 25,
    };
    /// The fill of the row of a shortcut that records: the accent at nine in a hundred.
    pub const RECORDING_ROW_FILL: Self = Self {
        color: Color::Accent,
        percent: 9,
    };
}
