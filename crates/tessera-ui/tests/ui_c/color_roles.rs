// SPDX-License-Identifier: GPL-3.0-or-later
//! Every semantic colour role has an entry in the core table the providers fall back to for
//! what cannot name a theme colour; each provider crate proves its own native table the same
//! way (`every_color_role_has_a_native_entry_in_each_provider_table`).

use tessera_ui::toolkit::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};

#[test]
fn every_color_role_has_a_native_entry_in_each_provider_table() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for &role in Color::ALL {
            let resolved = DefaultThemePalette.color(role, scheme);
            assert_eq!(resolved.alpha_percent, 100, "{role:?} in {scheme:?}");
            assert_eq!(
                [resolved.red, resolved.green, resolved.blue],
                role.srgb(scheme.is_dark()),
                "{role:?} in {scheme:?}"
            );
        }
    }
}

#[test]
fn page_and_text_roles_differ_between_schemes() {
    for role in [Color::WindowBackground, Color::Text] {
        assert_ne!(role.srgb(false), role.srgb(true), "{role:?}");
    }
}

/// The warning colour paints marks (the glyph of a banner or a status card), so it holds the 3:1
/// of a graphical object on every surface of its scheme and on the band of a warning, which mixes
/// a share of the same colour into the card.
#[test]
fn the_warning_mark_holds_three_to_one_on_every_surface_and_band() {
    use tessera_ui::provider::Design;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::names::ColorSpec;
    use tessera_ui::wcag::contrast_ratio;

    let channels = |[r, g, b]: [u8; 3]| [r, g, b].map(f64::from);
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let dark = scheme.is_dark();
        let mark = channels(Color::Warning.srgb(dark));
        for surface in [
            Color::WindowBackground,
            Color::Card,
            Color::Field,
            Color::Surface,
            Color::Inset,
            Color::Hover,
            Color::Sidebar,
        ] {
            let ratio = contrast_ratio(mark, channels(surface.srgb(dark)));
            assert!(ratio >= 3.0, "{surface:?} in {scheme:?}: {ratio:.2}:1");
        }
        for &design in Design::ALL {
            let share = DrawnValues::for_design(design).notice_fill_percent;
            let band = ColorSpec::role(Color::Card)
                .mixed(Color::Warning, share)
                .resolve(dark);
            let ratio = contrast_ratio(mark, channels([band.red, band.green, band.blue]));
            assert!(
                ratio >= 3.0,
                "band of {design:?} in {scheme:?}: {ratio:.2}:1"
            );
        }
    }
}
