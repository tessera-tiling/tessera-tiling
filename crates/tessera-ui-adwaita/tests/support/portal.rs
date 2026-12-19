// SPDX-License-Identifier: GPL-3.0-or-later
//! A colour-scheme source with no portal.

/// A colour-scheme source with no portal and no background: only the theme name answers.
pub struct NoPortal(pub &'static str);

impl tessera_ui_adwaita::platform::color_scheme::ColorSchemeSource for NoPortal {
    fn portal(&self) -> Option<tessera_ui_adwaita::platform::color_scheme::ColorScheme> {
        None
    }
    fn theme_name(&self) -> String {
        self.0.to_owned()
    }
    fn background(&self) -> Option<[f32; 3]> {
        None
    }
}
