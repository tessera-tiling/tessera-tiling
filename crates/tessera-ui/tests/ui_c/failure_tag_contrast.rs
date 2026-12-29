// SPDX-License-Identifier: GPL-3.0-or-later

use tessera_ui::hud::HudColor;
use tessera_ui::toolkit::component::TagTone;
use tessera_ui::toolkit::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};
use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};

struct AlternatePalette;

impl ThemePalette for AlternatePalette {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        let [red, green, blue] = match (role, scheme) {
            (Color::Danger, ColorScheme::Light) => [140, 20, 20],
            (Color::Danger, ColorScheme::Dark) => [255, 190, 180],
            (Color::Card, ColorScheme::Light) => [245, 240, 235],
            (Color::Card, ColorScheme::Dark) => [35, 40, 45],
            _ => return DefaultThemePalette.color(role, scheme),
        };
        HudColor {
            red,
            green,
            blue,
            alpha_percent: 100,
        }
    }
}
struct BreezePalette;

impl ThemePalette for BreezePalette {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        if role == Color::Danger {
            HudColor {
                red: 218,
                green: 68,
                blue: 83,
                alpha_percent: 100,
            }
        } else {
            DefaultThemePalette.color(role, scheme)
        }
    }
}

fn assert_readable(palette: &dyn ThemePalette, scheme: ColorScheme) {
    let ink = TagTone::failure_ink(palette, scheme);
    let fill = TagTone::FAILURE_FILL.resolve_with(palette, scheme);
    let danger = palette.color(Color::Danger, scheme);
    assert_eq!(fill.alpha_percent, 100);
    assert_eq!(
        [fill.red, fill.green, fill.blue],
        [danger.red, danger.green, danger.blue]
    );
    let ink = [ink.red, ink.green, ink.blue];
    let ground = [fill.red, fill.green, fill.blue].map(f64::from);
    let ratio = contrast_ratio(ink.map(f64::from), ground);
    let other = if ink == [0; 3] { [255.0; 3] } else { [0.0; 3] };
    assert!(ink == [0; 3] || ink == [255; 3]);
    assert!(ratio >= contrast_ratio(other, ground));
    assert!(ratio >= AA_NORMAL_TEXT_RATIO, "{scheme:?}: {ratio}");
}

#[test]
fn failure_tag_is_readable_in_default_light_and_dark_schemes() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        assert_readable(&DefaultThemePalette, scheme);
    }
}
#[test]
fn failure_tag_is_readable_in_breeze_light_and_dark_schemes() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        assert_readable(&BreezePalette, scheme);
    }
}

#[test]
fn failure_tag_resolves_and_is_readable_in_alternate_light_and_dark_themes() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        assert_readable(&AlternatePalette, scheme);
    }
}
