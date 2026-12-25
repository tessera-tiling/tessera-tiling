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

/// A palette of high contrast holds 7:1 for secondary text on the window and on the ground
/// tinted with the accent; a normal palette keeps the share of the role.
#[rstest::rstest]
#[case::light_scheme_of_the_kde_visit([0, 0, 0], [255, 255, 255], [197, 231, 248], true)]
#[case::dark_scheme_of_the_kde_visit([255, 255, 255], [0, 0, 0], [18, 52, 70], true)]
#[case::yellow_on_black([255, 255, 0], [0, 0, 0], [18, 52, 70], true)]
#[case::breeze_light([35, 38, 41], [239, 240, 241], [186, 221, 238], false)]
#[case::breeze_dark([252, 252, 252], [32, 35, 38], [41, 77, 96], false)]
fn secondary_text_reaches_seven_to_one_only_in_a_palette_of_high_contrast(
    #[case] ink: [u8; 3],
    #[case] window: [u8; 3],
    #[case] tinted: [u8; 3],
    #[case] high_contrast: bool,
) {
    let role = f64::from(Color::SecondaryText.emphasis_percent().expect("a share")) / 100.0;
    let floor = tessera_ui::wcag::secondary_text_floor(ink, window, &[tinted]);
    if !high_contrast {
        assert_eq!(floor, 0.0, "the share of the role stays");
        return;
    }
    // Drawn as an alpha of 8 bits and pixels of 8 bits, both taken towards less contrast.
    let share = (role.max(floor) * 255.0).floor() / 255.0;
    for ground in [window, tinted] {
        let seen: [f64; 3] = std::array::from_fn(|channel| {
            let ground = f64::from(ground[channel]);
            ground + ((f64::from(ink[channel]) - ground) * share).trunc()
        });
        let ratio = tessera_ui::wcag::contrast_ratio(seen, ground.map(f64::from));
        assert!(ratio >= 7.0, "{ratio:.2}:1 on {ground:?} at {share}");
    }
}
