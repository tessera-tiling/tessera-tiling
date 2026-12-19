// SPDX-License-Identifier: GPL-3.0-or-later
//! Host desktop appearance preferences and pure color-scheme classification.

use crate::toolkit::names::ColorScheme;
use crate::wcag::relative_luminance;

/// Relative luminance threshold separating dark and light background colors.
const DARK_LUMINANCE_THRESHOLD: f64 = 0.25;

/// Neutral interface to the host desktop environment's appearance and
/// accessibility preferences.
pub trait EnvironmentAppearance {
    /// Effective color scheme reported by the host environment.
    fn color_scheme(&self) -> ColorScheme;

    /// Whether the user requested reduced motion.
    fn prefers_reduced_motion(&self) -> bool {
        false
    }

    /// Whether the user requested high contrast.
    fn prefers_high_contrast(&self) -> bool {
        false
    }
}

/// Classifies a desktop theme as [`ColorScheme::Dark`] or [`ColorScheme::Light`].
///
/// When a normalized RGB background color (`0.0..=1.0` per channel) is provided,
/// its WCAG relative luminance decides the scheme. Otherwise, `theme_name` is
/// inspected case-insensitively for `"dark"`, defaulting to [`ColorScheme::Light`].
#[must_use]
pub fn classify_color_scheme(theme_name: Option<&str>, bg_rgb: Option<[f32; 3]>) -> ColorScheme {
    if let Some([r, g, b]) = bg_rgb {
        let luminance = relative_luminance([
            f64::from(r.clamp(0.0, 1.0)) * 255.0,
            f64::from(g.clamp(0.0, 1.0)) * 255.0,
            f64::from(b.clamp(0.0, 1.0)) * 255.0,
        ]);
        return if luminance < DARK_LUMINANCE_THRESHOLD {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        };
    }

    if let Some(name) = theme_name
        && name.to_ascii_lowercase().contains("dark")
    {
        return ColorScheme::Dark;
    }

    ColorScheme::Light
}

/// The color scheme a preview appearance request names, or [`None`] when the host's stands.
///
/// The single decision behind every `TESSERA_PREVIEW_APPEARANCE` reader: `"light"` pins
/// [`ColorScheme::Light`], `"dark"` (and `"escuro"`, kept from the Qt preview) pins
/// [`ColorScheme::Dark`]. Anything else — unset, empty or unknown — leaves the host's
/// appearance standing, and each provider applies its own default for it. A provider turns
/// the scheme into its native appearance object; it never reinterprets the names.
#[must_use]
pub fn preview_color_scheme(value: Option<&str>) -> Option<ColorScheme> {
    match value {
        Some("light") => Some(ColorScheme::Light),
        Some("dark" | "escuro") => Some(ColorScheme::Dark),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeAppearance {
        scheme: ColorScheme,
    }

    impl EnvironmentAppearance for FakeAppearance {
        fn color_scheme(&self) -> ColorScheme {
            self.scheme
        }
    }

    #[test]
    fn background_luminance_takes_precedence_over_theme_name() {
        assert_eq!(
            classify_color_scheme(Some("Adwaita"), Some([0.1, 0.1, 0.12])),
            ColorScheme::Dark
        );
        assert_eq!(
            classify_color_scheme(Some("CustomDark"), Some([0.95, 0.95, 0.96])),
            ColorScheme::Light
        );
    }

    #[test]
    fn theme_name_fallback_detects_dark_variants_and_defaults_to_light() {
        assert_eq!(
            classify_color_scheme(Some("Adwaita-dark"), None),
            ColorScheme::Dark
        );
        assert_eq!(
            classify_color_scheme(Some("BreezeDark"), None),
            ColorScheme::Dark
        );
        assert_eq!(
            classify_color_scheme(Some("Adwaita"), None),
            ColorScheme::Light
        );
        assert_eq!(classify_color_scheme(None, None), ColorScheme::Light);
    }

    #[test]
    fn environment_appearance_defaults_accessibility_flags_to_false() {
        let appearance = FakeAppearance {
            scheme: ColorScheme::Dark,
        };
        assert_eq!(appearance.color_scheme(), ColorScheme::Dark);
        assert!(!appearance.prefers_reduced_motion());
        assert!(!appearance.prefers_high_contrast());
    }

    #[test]
    fn preview_appearance_names_pin_the_scheme_and_anything_else_stands() {
        assert_eq!(
            preview_color_scheme(Some("light")),
            Some(ColorScheme::Light)
        );
        assert_eq!(preview_color_scheme(Some("dark")), Some(ColorScheme::Dark));
        assert_eq!(
            preview_color_scheme(Some("escuro")),
            Some(ColorScheme::Dark)
        );
        assert_eq!(preview_color_scheme(None), None);
        assert_eq!(preview_color_scheme(Some("")), None);
        assert_eq!(preview_color_scheme(Some("banana")), None);
    }
}

/// The colours of a dark native palette, as `(red, green, blue)`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativePalette {
    /// Window background.
    pub window: (u8, u8, u8),
    /// Background of views and fields.
    pub view: (u8, u8, u8),
    /// Background of buttons and tooltips.
    pub button: (u8, u8, u8),
    /// Text.
    pub text: (u8, u8, u8),
    /// Secondary text.
    pub muted: (u8, u8, u8),
    /// Accent.
    pub accent: (u8, u8, u8),
    /// The middle tone of the base colours: what a toolkit paints between window and view.
    pub mid: (u8, u8, u8),
    /// The lighter tone of the base colours: what a toolkit paints as a raised surface.
    pub light: (u8, u8, u8),
    /// The brightest text tone: what a toolkit paints on a bright surface.
    pub bright: (u8, u8, u8),
}

/// The dark palette a provider applies when the dark scheme is forced.
pub const DARK_NATIVE_PALETTE: NativePalette = NativePalette {
    window: (0x23, 0x26, 0x29),
    view: (0x1b, 0x1e, 0x20),
    button: (0x31, 0x36, 0x3b),
    text: (0xef, 0xf0, 0xf1),
    muted: (0xa1, 0xa9, 0xb1),
    accent: (0x3d, 0xae, 0xe9),
    mid: (0x3c, 0x42, 0x48),
    light: (0x3c, 0x42, 0x48),
    bright: (0xff, 0xff, 0xff),
};
