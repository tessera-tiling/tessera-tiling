// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI Preferences window: the page shell drawn from the core's navigation tree.
//!
//! Semantic color palette for WinUI 3 / Win32 surfaces.

pub mod pages;
pub mod paint;
pub mod svg;
pub mod window;

use tessera_ui::hud::HudColor;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};

/// Semantic color palette for WinUI 3 / Win32 surfaces.
#[derive(Clone, Copy, Debug, Default)]
pub struct WinUiThemePalette;

impl ThemePalette for WinUiThemePalette {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        if role == Color::Outline {
            DrawnValues::windows_outline_spec().resolve_with(&DefaultThemePalette, scheme)
        } else {
            DefaultThemePalette.color(role, scheme)
        }
    }
}

#[cfg(test)]
mod tests;
