// SPDX-License-Identifier: GPL-3.0-or-later
//! Requested and resolved UI colour schemes.
/// Maximum time, in milliseconds, to wait for a portal color-scheme response.
pub const PORTAL_TIMEOUT_MS: i32 = 500;

/// The user's scheme choice. `System` follows the platform's effective scheme.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SchemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

/// A resolved scheme providers can render.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EffectiveScheme {
    Light,
    Dark,
}
impl EffectiveScheme {
    /// Classifies normalized RGB foreground color as implied scheme.
    ///
    /// Light foreground text implies a dark scheme; dark foreground text implies a light scheme.
    #[must_use]
    pub fn from_foreground_rgb([red, green, blue]: [f32; 3]) -> Self {
        if 0.299 * red + 0.587 * green + 0.114 * blue > 0.5 {
            Self::Dark
        } else {
            Self::Light
        }
    }
}

impl SchemeChoice {
    /// Resolves this choice against the scheme reported by the platform.
    pub const fn resolve(self, system: EffectiveScheme) -> EffectiveScheme {
        match self {
            Self::System => system,
            Self::Light => EffectiveScheme::Light,
            Self::Dark => EffectiveScheme::Dark,
        }
    }
}

impl SchemeChoice {
    /// The code a plugin reads across the dynamic-library boundary: `0` System, `1` Light,
    /// `2` Dark. A Rust enum is not a stable boundary type; the code is.
    pub const fn code(self) -> u8 {
        match self {
            Self::System => 0,
            Self::Light => 1,
            Self::Dark => 2,
        }
    }

    /// The choice a [`code`](Self::code) names, or `None` for any other value.
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::System),
            1 => Some(Self::Light),
            2 => Some(Self::Dark),
            _ => None,
        }
    }
}

impl From<tessera_settings::ThemePreference> for SchemeChoice {
    /// `Auto` follows the platform; `Light` and `Dark` override it.
    fn from(theme: tessera_settings::ThemePreference) -> Self {
        match theme {
            tessera_settings::ThemePreference::Auto => Self::System,
            tessera_settings::ThemePreference::Light => Self::Light,
            tessera_settings::ThemePreference::Dark => Self::Dark,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foreground_color_classifies_the_implied_scheme() {
        assert_eq!(
            EffectiveScheme::from_foreground_rgb([1.0, 1.0, 1.0]),
            EffectiveScheme::Dark
        );
        assert_eq!(
            EffectiveScheme::from_foreground_rgb([0.0, 0.0, 0.0]),
            EffectiveScheme::Light
        );
        assert_eq!(
            EffectiveScheme::from_foreground_rgb([0.5, 0.5, 0.5]),
            EffectiveScheme::Light
        );
    }

    #[test]
    fn system_follows_platform_while_explicit_choices_override_it() {
        assert_eq!(
            SchemeChoice::System.resolve(EffectiveScheme::Dark),
            EffectiveScheme::Dark
        );
        assert_eq!(
            SchemeChoice::Light.resolve(EffectiveScheme::Dark),
            EffectiveScheme::Light
        );
        assert_eq!(
            SchemeChoice::Dark.resolve(EffectiveScheme::Light),
            EffectiveScheme::Dark
        );
    }

    #[test]
    fn each_theme_preference_maps_to_its_choice() {
        use tessera_settings::ThemePreference;
        assert_eq!(
            SchemeChoice::from(ThemePreference::Auto),
            SchemeChoice::System
        );
        assert_eq!(
            SchemeChoice::from(ThemePreference::Light),
            SchemeChoice::Light
        );
        assert_eq!(
            SchemeChoice::from(ThemePreference::Dark),
            SchemeChoice::Dark
        );
    }

    #[test]
    fn a_theme_preference_resolves_against_the_platform_scheme() {
        use tessera_settings::ThemePreference;
        let platform = EffectiveScheme::Dark;
        assert_eq!(
            SchemeChoice::from(ThemePreference::Auto).resolve(platform),
            EffectiveScheme::Dark
        );
        assert_eq!(
            SchemeChoice::from(ThemePreference::Light).resolve(platform),
            EffectiveScheme::Light
        );
        assert_eq!(
            SchemeChoice::from(ThemePreference::Dark).resolve(EffectiveScheme::Light),
            EffectiveScheme::Dark
        );
    }
}
