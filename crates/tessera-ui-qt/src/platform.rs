// SPDX-License-Identifier: GPL-3.0-or-later
//! The code that touches Qt itself: the cxx-qt bridges, the C++ shim, the wake pipe.

mod about;
mod appearance;
mod areas;
pub mod bridge;
pub mod instance;
mod layouts;
mod rules;
mod settings;
pub mod shim;
mod shortcuts;
pub mod wake;

pub use appearance::QtSystemAppearance;

use tessera_ui::toolkit::appearance::{EnvironmentAppearance, classify_color_scheme};
use tessera_ui::toolkit::names::ColorScheme;

/// [`EnvironmentAppearance`] adapter for Qt / KDE Plasma desktop sessions.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QtEnvironmentAppearance {
    theme_name: Option<String>,
    bg_rgb: Option<[f32; 3]>,
    reduced_motion: bool,
    high_contrast: bool,
}

impl QtEnvironmentAppearance {
    /// Creates an appearance adapter from optional theme name, normalized sRGB background, and
    /// accessibility flags.
    #[must_use]
    pub const fn new(
        theme_name: Option<String>,
        bg_rgb: Option<[f32; 3]>,
        reduced_motion: bool,
        high_contrast: bool,
    ) -> Self {
        Self {
            theme_name,
            bg_rgb,
            reduced_motion,
            high_contrast,
        }
    }
}

impl EnvironmentAppearance for QtEnvironmentAppearance {
    fn color_scheme(&self) -> ColorScheme {
        classify_color_scheme(self.theme_name.as_deref(), self.bg_rgb)
    }

    fn prefers_reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    fn prefers_high_contrast(&self) -> bool {
        self.high_contrast
    }
}

/// The least contrast of text on window that marks a high-contrast colour scheme.
const HIGH_CONTRAST_RATIO: f64 = 20.0;

/// Whether the colour scheme in force is a high-contrast one. KDE Plasma has no setting that says
/// so: the person picks a colour scheme. Only near black and near white reach this ratio (Breeze
/// and Breeze Dark stay under 16).
pub(crate) fn scheme_has_high_contrast() -> bool {
    let channels = |(red, green, blue): (u8, u8, u8)| [red, green, blue].map(f64::from);
    tessera_ui::wcag::contrast_ratio(
        channels(shim::window_text()),
        channels(shim::window_background()),
    ) >= HIGH_CONTRAST_RATIO
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qt_environment_appearance_classifies_scheme_and_flags() {
        let dark = QtEnvironmentAppearance::new(Some("BreezeDark".to_owned()), None, true, false);
        assert_eq!(dark.color_scheme(), ColorScheme::Dark);
        assert!(dark.prefers_reduced_motion());
        assert!(!dark.prefers_high_contrast());

        let light = QtEnvironmentAppearance::new(
            Some("Breeze".to_owned()),
            Some([0.95, 0.95, 0.96]),
            false,
            true,
        );
        assert_eq!(light.color_scheme(), ColorScheme::Light);
        assert!(!light.prefers_reduced_motion());
        assert!(light.prefers_high_contrast());
    }
}
