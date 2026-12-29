// SPDX-License-Identifier: GPL-3.0-or-later
//! Host desktop appearance preferences and pure color-scheme classification.

use crate::color_scheme::SchemeChoice;
use crate::toolkit::names::ColorScheme;
use crate::wcag::relative_luminance;
use std::ffi::CStr;
use std::time::Duration;

/// Maximum wait for one desktop-settings portal query.
pub const SETTINGS_PORTAL_READ_TIMEOUT: Duration = Duration::from_secs(25);

/// Interval between desktop-settings bus polls.
pub const SETTINGS_PORTAL_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Whether the GNOME animation preference should be read after a portal response.
/// Any numeric portal report is authoritative, even if it does not request reduced motion.
#[must_use]
pub const fn should_read_gnome_motion_fallback(portal_setting: Option<u32>) -> bool {
    portal_setting.is_none()
}

/// Resolves portal and GNOME animation facts into the session motion preference.
#[must_use]
pub fn reduced_motion_from_sources(
    portal_setting: Option<u32>,
    gnome_animations_enabled: Option<bool>,
) -> bool {
    if should_read_gnome_motion_fallback(portal_setting) {
        gnome_animations_enabled == Some(false)
    } else {
        portal_setting == Some(1)
    }
}

/// Classifies a native long-animation duration as a reduced-motion preference.
/// Kirigami reports zero or one millisecond when animations are disabled.
#[must_use]
pub const fn reduced_motion_for_long_duration(milliseconds: i32) -> bool {
    milliseconds <= 1
}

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

/// The portal wins; a dark name avoids probing a theme that has not activated yet.
pub fn desktop_color_scheme(
    portal: Option<ColorScheme>,
    theme: impl FnOnce() -> String,
    background: impl FnOnce() -> Option<[f32; 3]>,
) -> ColorScheme {
    portal.unwrap_or_else(|| {
        let name = theme();
        if classify_color_scheme(Some(&name), None) == ColorScheme::Dark {
            ColorScheme::Dark
        } else {
            classify_color_scheme(Some(&name), background())
        }
    })
}

/// A portal-aware native theme follows its own setting. Force only the dark local fallback.
pub fn adwaita_system_scheme(
    portal: Option<ColorScheme>,
    local: impl FnOnce() -> ColorScheme,
) -> SchemeChoice {
    if portal.is_none() && local() == ColorScheme::Dark {
        SchemeChoice::Dark
    } else {
        SchemeChoice::System
    }
}

pub fn composite_theme_background(
    [red, green, blue, alpha]: [f32; 4],
    window: Option<[f32; 3]>,
) -> [f32; 3] {
    let [wr, wg, wb] = window.unwrap_or([1.0; 3]);
    [
        red * alpha + wr * (1.0 - alpha),
        green * alpha + wg * (1.0 - alpha),
        blue * alpha + wb * (1.0 - alpha),
    ]
}

pub fn gtk_preview_design(desktop: &str) -> crate::Design {
    if crate::provider::is_xfce_desktop(desktop) {
        crate::Design::Xfce
    } else {
        crate::Design::Gnome
    }
}

pub const fn preferred_kde_schemes(dark: bool) -> &'static [&'static CStr] {
    if dark {
        &[c"BreezeDark", c"Breeze Dark"]
    } else {
        &[c"BreezeLight", c"Breeze Light", c"Breeze"]
    }
}

pub fn palette_dark([red, green, blue]: [f64; 3]) -> bool {
    0.299 * red + 0.587 * green + 0.114 * blue <= 0.5
}

pub fn keeps_native_palette(choice: SchemeChoice, dark: bool, high_contrast: bool) -> bool {
    choice == SchemeChoice::System || high_contrast || (choice == SchemeChoice::Dark) == dark
}

pub const fn panel_dark(host_dark: bool, lightness: f64) -> bool {
    host_dark || lightness < 0.5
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

    #[test]
    fn motion_portal_query_and_poll_use_the_shared_deadlines() {
        assert_eq!(SETTINGS_PORTAL_READ_TIMEOUT, Duration::from_secs(25));
        assert_eq!(SETTINGS_PORTAL_POLL_INTERVAL, Duration::from_secs(1));
    }

    #[test]
    fn motion_defaults_to_false_and_any_numeric_portal_answer_overrides_gnome() {
        assert!(!reduced_motion_from_sources(None, None));
        assert!(reduced_motion_from_sources(None, Some(false)));
        assert!(!reduced_motion_from_sources(None, Some(true)));
        assert!(!reduced_motion_from_sources(Some(0), Some(false)));
        assert!(reduced_motion_from_sources(Some(1), Some(true)));
        assert!(!reduced_motion_from_sources(Some(2), Some(false)));
    }

    #[test]
    fn any_numeric_portal_value_suppresses_the_gnome_fallback_read() {
        assert!(should_read_gnome_motion_fallback(None));
        for value in [0, 1, 2] {
            assert!(!should_read_gnome_motion_fallback(Some(value)));
        }
    }

    #[test]
    fn a_long_animation_duration_of_one_millisecond_or_less_means_reduced_motion() {
        assert!(reduced_motion_for_long_duration(0));
        assert!(reduced_motion_for_long_duration(1));
        assert!(!reduced_motion_for_long_duration(2));
    }
}

#[cfg(test)]
mod schemes;
