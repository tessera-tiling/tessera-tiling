// SPDX-License-Identifier: GPL-3.0-or-later

use tessera_ui::hud::HudColor;
use tessera_ui::toolkit::component::TagTone;
use tessera_ui::toolkit::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};
use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, composite, contrast_ratio};

type Rgb = [u8; 3];

/// The danger, card and window colours of a theme; the core's own for every other role.
struct Theme(Option<[Rgb; 3]>);

impl ThemePalette for Theme {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        let listed = self.0.and_then(|[danger, card, window]| match role {
            Color::Danger => Some(danger),
            Color::Card => Some(card),
            Color::WindowBackground => Some(window),
            _ => None,
        });
        let Some([red, green, blue]) = listed else {
            return DefaultThemePalette.color(role, scheme);
        };
        HudColor {
            red,
            green,
            blue,
            alpha_percent: 100,
        }
    }
}

/// The fill is the danger colour at 16 %, and the ink is the danger colour too, moved only where
/// it does not read on that fill over a surface a row lies on.
#[rstest::rstest]
#[case::default_light(ColorScheme::Light, None)]
#[case::default_dark(ColorScheme::Dark, None)]
#[case::breeze_light(ColorScheme::Light, Some([[218, 68, 83], [255, 255, 255], [239, 240, 241]]))]
#[case::breeze_dark(ColorScheme::Dark, Some([[218, 68, 83], [32, 35, 38], [32, 35, 38]]))]
#[case::alternate_light(ColorScheme::Light, Some([[140, 20, 20], [245, 240, 235], [250, 250, 250]]))]
#[case::alternate_dark(ColorScheme::Dark, Some([[255, 190, 180], [35, 40, 45], [36, 36, 36]]))]
fn a_failure_tag_reads_in_danger_ink_on_its_tint(
    #[case] scheme: ColorScheme,
    #[case] theme: Option<[Rgb; 3]>,
) {
    let palette = Theme(theme);
    let rgb = |color: HudColor| [color.red, color.green, color.blue];
    let danger = rgb(palette.color(Color::Danger, scheme));
    let fill = TagTone::FAILURE_FILL.resolve_with(&palette, scheme);
    assert_eq!((rgb(fill), fill.alpha_percent), (danger, 16));

    let ink = rgb(TagTone::failure_ink(&palette, scheme));
    let least = |ink: Rgb| {
        [Color::Card, Color::WindowBackground, Color::Inset]
            .map(|role| composite(danger, rgb(palette.color(role, scheme)), 0.16))
            .map(|ground| contrast_ratio(ink.map(f64::from), ground.map(f64::from)))
            .into_iter()
            .fold(f64::INFINITY, f64::min)
    };
    let ratio = least(ink);
    assert!(ratio >= AA_NORMAL_TEXT_RATIO, "{ink:?}: {ratio:.2}:1");
    if least(danger) >= AA_NORMAL_TEXT_RATIO {
        assert_eq!(ink, danger, "a danger colour that reads stays as it is");
    } else {
        assert!(
            ratio < 4.6,
            "{ink:?} moved further than it needs: {ratio:.2}:1"
        );
    }
}
