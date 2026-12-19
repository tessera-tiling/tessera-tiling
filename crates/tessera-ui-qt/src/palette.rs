// SPDX-License-Identifier: GPL-3.0-or-later
//! A colour role as text, for the places Qt cannot name a theme colour: the JSON the QML reads
//! and the HUD card.

use tessera_ui::hud::HudColor;
use tessera_ui::toolkit::names::ColorSpec;

/// `spec` as an sRGB colour and an opacity in percent, read from the core's table.
pub fn resolve(spec: ColorSpec, dark: bool) -> HudColor {
    spec.resolve(dark)
}

/// `#rrggbb` when opaque, else `#aarrggbb`.
pub fn css(spec: ColorSpec, dark: bool) -> String {
    let color = resolve(spec, dark);
    if color.alpha_percent == 100 {
        return format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue);
    }
    qml(spec, dark)
}

/// `#aarrggbb`, the text Qt reads a translucent colour from.
pub fn qml(spec: ColorSpec, dark: bool) -> String {
    crate::hud::qml_color(resolve(spec, dark))
}

/// Semantic color palette for Qt/Kirigami surfaces.
#[derive(Clone, Copy, Debug, Default)]
pub struct QtThemePalette;

impl tessera_ui::toolkit::names::ThemePalette for QtThemePalette {
    fn color(
        &self,
        role: tessera_ui::toolkit::names::Color,
        scheme: tessera_ui::toolkit::names::ColorScheme,
    ) -> HudColor {
        resolve(
            ColorSpec {
                role,
                alpha: 100,
                mix: None,
            },
            scheme.is_dark(),
        )
    }
}
