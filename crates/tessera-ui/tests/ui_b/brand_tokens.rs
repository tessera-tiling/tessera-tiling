// SPDX-License-Identifier: GPL-3.0-or-later
//! The brand colours are written once for the application icon; the previews and the
//! HUD read the theme accent role instead.

use tessera_ui::hud::HUD_CARD;
use tessera_ui::preview::PreviewColor;
use tessera_ui::preview::PreviewPalette;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Color;

const PALETTE_DARK: PreviewPalette = DrawnValues::DEFAULT.dark.preview;
const PALETTE_LIGHT: PreviewPalette = DrawnValues::DEFAULT.light.preview;

#[test]
fn the_previews_wear_the_accent_role_not_the_tokens() {
    for ((palette, dark), name) in [(PALETTE_DARK, true), (PALETTE_LIGHT, false)]
        .into_iter()
        .zip(["dark", "light"])
    {
        let accent = |color: Color| {
            let [red, green, blue] = color.srgb(dark);
            PreviewColor(red, green, blue)
        };
        assert_eq!(palette.accent.fill, accent(Color::Accent), "{name}");
        assert_eq!(palette.accent.stroke, accent(Color::Accent), "{name}");
        assert_eq!(palette.accent.dots, accent(Color::OnAccent), "{name}");
        assert_eq!(palette.window.stroke, accent(Color::Accent), "{name}");
    }
}

#[test]
fn brand_is_not_used_for_surfaces() {
    // D1: the brand teal is for the application icon and the brand mark only. Badges, selection,
    // HUD tiles and the tray thumbnail read the accent role; the HUD card reads the overlay roles.
    // The fixed preview palettes (`PALETTE_*`) keep the brand tokens for the icon artwork.
    assert_eq!(HUD_CARD.main_tile.role, Color::OverlayAccent);
    assert_eq!(HUD_CARD.background.role, Color::Overlay);
    for scheme in [DrawnValues::DEFAULT.dark, DrawnValues::DEFAULT.light] {
        assert_eq!(scheme.accent_soft.role, Color::Accent);
    }
}
#[test]
fn no_surface_reads_the_brand_teal() {
    // 1.7: with a synthetic non-teal accent, every surface the reader sees follows the theme
    // accent, never the brand tokens. The icon artwork is the only exception (see
    // `application_icon.rs`).
    use tessera_core::layout::LayoutId;
    let orange = PreviewColor(0xc2, 0x41, 0x0f);
    let drawn = DrawnValues::DEFAULT.with_accent(orange);
    let teals = [
        tessera_ui::brand::DARK.brand,
        tessera_ui::brand::DARK.soft,
        tessera_ui::brand::LIGHT.brand,
        tessera_ui::brand::LIGHT.soft,
    ];
    for (scheme, name) in [(&drawn.dark, "dark"), (&drawn.light, "light")] {
        assert_eq!(scheme.preview.accent.fill, orange, "{name}");
        assert_eq!(scheme.accent_soft.role, Color::Accent, "{name}");
        assert_eq!(
            tessera_ui::preferences::diagram::stroke_color(&drawn, name == "dark"),
            orange,
            "{name} diagram"
        );
    }
    let plan = tessera_ui::preview::tiles::menu_thumbnail_plan(LayoutId::Grid, &drawn)
        .expect("a menu thumbnail");
    assert_eq!(plan.accent, orange);
    for surface in [
        drawn.light.preview.accent.fill,
        plan.accent,
        plan.ink,
        tessera_ui::preferences::diagram::stroke_color(&drawn, false),
    ] {
        assert!(!teals.contains(&surface), "{surface:?} is a brand teal");
    }
}
