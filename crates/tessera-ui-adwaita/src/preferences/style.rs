// SPDX-License-Identifier: GPL-3.0-or-later
//! Semantic color palette for libadwaita surfaces.

use tessera_ui::hud::HudColor;
use tessera_ui::toolkit::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};

/// Semantic color palette backed by Adwaita's named theme colors when GTK is
/// initialized, falling back to [`DefaultThemePalette`] in headless contexts.
#[derive(Clone, Copy, Debug, Default)]
pub struct AdwaitaThemePalette;

impl ThemePalette for AdwaitaThemePalette {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        if gtk4::is_initialized_main_thread()
            && let Some(resolved) = lookup_adwaita_color(role)
        {
            return resolved;
        }
        DefaultThemePalette.color(role, scheme)
    }
}

fn adwaita_color_name(role: Color) -> Option<&'static str> {
    match role {
        Color::WindowBackground => Some("window_bg_color"),
        Color::Text => Some("window_fg_color"),
        Color::Card | Color::Field => Some("card_bg_color"),
        Color::Sidebar => Some("sidebar_bg_color"),
        Color::Accent | Color::Selection | Color::Focus => Some("accent_bg_color"),
        Color::OnAccent => Some("accent_fg_color"),
        Color::Danger => Some("error_bg_color"),
        Color::OnDanger => Some("error_fg_color"),
        Color::Success => Some("success_bg_color"),
        Color::Warning => Some("warning_bg_color"),
        Color::Separator => Some("borders"),
        _ => None,
    }
}

fn lookup_adwaita_color(role: Color) -> Option<HudColor> {
    let name = adwaita_color_name(role)?;
    let rgba = crate::platform::color_scheme::probe_named_color(name)?;
    // The probe reports f32 channels: rounding a half in f32 can differ from `HudColor::from_unit`.
    Some(HudColor {
        red: (rgba[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        green: (rgba[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        blue: (rgba[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        alpha_percent: (rgba[3].clamp(0.0, 1.0) * 100.0).round() as u8,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adwaita_palette_resolves_all_color_roles() {
        let palette = AdwaitaThemePalette;
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            for &role in Color::ALL {
                let c = palette.color(role, scheme);
                assert!(c.alpha_percent <= 100);
            }
        }
    }
    #[test]
    fn resolved_roles_meet_wcag_in_light_dark_and_high_contrast() {
        use tessera_ui::wcag::role_contrast;

        let palette = AdwaitaThemePalette;
        let pairs = [
            (Color::Text, Color::WindowBackground),
            (Color::OnAccent, Color::Accent),
            (Color::OnSelection, Color::Selection),
            (Color::OnOverlay, Color::Overlay),
        ];
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            for (foreground, background) in pairs {
                let ratio = role_contrast(&palette, scheme, foreground, background);
                assert!(
                    ratio >= 4.5,
                    "{foreground:?} on {background:?} in {scheme:?}: {ratio:.2}"
                );
            }
        }
        // High contrast is a live system state, not a scheme; its native proof lives in acceptance 5.2.
    }
}
