// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout HUD takes the theme accent, never the prototype teal.
//!
//! Owner rule (2026-12-03): the application defines no colour of its own, so
//! every tile the HUD draws reads the theme accent (`Color::Accent`). This
//! injects a synthetic non-teal accent through a [`ThemePalette`] and checks the
//! palette the thumbnail is painted from: each tile's fill and outline resolves
//! to that accent, and none of it is the hardcoded overlay teal.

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

/// Maps the accent role to [`SYNTHETIC`]; every other role keeps the core table.
struct SyntheticAccent;

impl ThemePalette for SyntheticAccent {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        if role == Color::Accent {
            SYNTHETIC
        } else {
            DefaultThemePalette.color(role, scheme)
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

    for tile in &plan.tiles {
        for (spec, part) in [(tile.fill, "fill"), (tile.stroke, "outline")] {
            assert_eq!(
                spec.role,
                Color::Accent,
                "a tile {part} reads the accent role"
            );
            let got = channels(spec);
            assert_eq!(got, synthetic, "a tile {part} takes the injected accent");
            assert_ne!(got, teal, "a tile {part} is not the hardcoded teal");
        }
    }
    if let Some(badge) = &plan.badge {
        assert_eq!(
            channels(badge.ink),
            synthetic,
            "the badge ink takes the accent"
        );
    }
}
