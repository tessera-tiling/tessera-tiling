// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout HUD takes the theme accent, never the prototype teal.
//!
//! A synthetic palette checks the readable main fill and the tinted secondary tiles
//! independently of the system theme.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudColor, HudNotice};
use tessera_ui::preview::tiles::hud_thumbnail_plan;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::{
    Color, ColorScheme, ColorSpec, DefaultThemePalette, ThemePalette,
};

/// A synthetic accent, chosen so it cannot be the prototype teal.
const SYNTHETIC: HudColor = HudColor {
    red: 0xab,
    green: 0x12,
    blue: 0x34,
    alpha_percent: 100,
};

/// Maps the accent paint roles to the injected accent and its readable fill.
struct SyntheticAccent;

impl ThemePalette for SyntheticAccent {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        match role {
            Color::Accent => SYNTHETIC,
            Color::OverlayAccent => {
                let (fill, _) = tessera_ui::accent::accent_fill([
                    SYNTHETIC.red,
                    SYNTHETIC.green,
                    SYNTHETIC.blue,
                ]);
                let [red, green, blue] = fill;
                HudColor {
                    red,
                    green,
                    blue,
                    alpha_percent: 100,
                }
            }
            _ => DefaultThemePalette.color(role, scheme),
        }
    }
}

fn channels(spec: ColorSpec) -> [u8; 3] {
    let color = spec.resolve_with(&SyntheticAccent, ColorScheme::Dark);
    [color.red, color.green, color.blue]
}

#[test]
fn the_hud_tiles_take_the_injected_accent_not_teal() {
    let teal = Color::OverlayAccent.srgb(false);
    let synthetic = [SYNTHETIC.red, SYNTHETIC.green, SYNTHETIC.blue];
    assert_ne!(
        synthetic, teal,
        "the injected accent is not the prototype teal"
    );

    let english = Localizer::with_locale("en");
    let tree = Hud::tree(&HudNotice::layout_card(
        LayoutId::Tall,
        None,
        None,
        &english,
    ));
    let miniature = tree
        .nodes()
        .find_map(|node| node.miniature.clone())
        .expect("a layout card has a miniature");
    let plan = hud_thumbnail_plan(&miniature, &DrawnValues::DEFAULT).expect("a thumbnail plan");
    assert!(!plan.tiles.is_empty(), "the HUD draws tiles");

    let (main, others) = plan.tiles.split_first().expect("a main window");
    assert_eq!(main.fill.role, Color::OverlayAccent);
    assert_eq!(
        channels(main.fill),
        tessera_ui::accent::accent_fill(synthetic).0
    );
    for tile in others {
        assert_eq!(tile.fill.role, Color::Accent);
        assert_eq!(channels(tile.fill), synthetic);
    }
    for tile in &plan.tiles {
        assert_eq!(tile.stroke.role, Color::Accent);
        assert_eq!(channels(tile.stroke), synthetic);
    }
    if let Some(badge) = &plan.badge {
        assert_eq!(
            channels(badge.ink),
            synthetic,
            "the badge ink takes the accent"
        );
    }
}
