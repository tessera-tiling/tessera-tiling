// SPDX-License-Identifier: GPL-3.0-or-later
//! Appearance decisions over the HUD surface abilities a toolkit reports.

use super::{HUD_CARD_MATERIAL_FILL, HudCard};
use crate::Platform;
use crate::toolkit::names::{ColorScheme, ColorSpec};

/// The dark HUD palette is independent of the window's scheme.
pub const HUD_SCHEME: ColorScheme = ColorScheme::Dark;

pub const fn hud_picture_scheme(contrast_dark: Option<bool>) -> ColorScheme {
    match contrast_dark {
        Some(false) => ColorScheme::Light,
        _ => HUD_SCHEME,
    }
}

/// AppKit's stack places the title and detail together when more than one field is drawn.
pub const fn center_hud_fields(fields: usize) -> bool {
    fields > 1
}

impl HudCard {
    pub fn symmetric_shadow_room(&self) -> u32 {
        (self.shadow_blur + self.shadow_offset_y).max(self.badge_room())
    }

    pub const fn gtk_surface(self, composited: bool, shaped: bool) -> Self {
        if shaped {
            self.for_shaped_window()
        } else if composited {
            self
        } else {
            self.without_clear_window(Platform::Linux)
        }
    }

    /// An opaque display cannot blend the entrance or the outer shadow.
    pub const fn gtk_composites(composited: bool) -> bool {
        composited
    }

    pub const fn border_ink(&self) -> ColorSpec {
        self.text
    }

    pub const fn material_fill(&self) -> ColorSpec {
        if self.background.alpha == 100 {
            self.background
        } else {
            HUD_CARD_MATERIAL_FILL
        }
    }

    pub fn material_border(&self) -> (f64, [f64; 4]) {
        if self.border_width == 0 {
            return (0.5, [1.0, 1.0, 1.0, 46.0 / 255.0]);
        }
        let ink = self.border_ink().resolve(HUD_SCHEME == ColorScheme::Dark);
        (
            f64::from(self.border_width),
            [
                f64::from(ink.red) / 255.0,
                f64::from(ink.green) / 255.0,
                f64::from(ink.blue) / 255.0,
                f64::from(ink.alpha_percent) / 100.0,
            ],
        )
    }
}
