// SPDX-License-Identifier: GPL-3.0-or-later
//! The code that touches Qt itself: the cxx-qt bridges, the C++ shim, the wake pipe.

mod about;
mod appearance;
mod areas;
mod artwork;
mod button_geometry;
#[cfg(feature = "probe")]
pub use artwork::test_clock as picture_test_clock;
pub mod bridge;
pub mod instance;
mod layouts;
mod rules;
mod settings;
mod shell_actions;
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
