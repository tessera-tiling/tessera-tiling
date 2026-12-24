// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_settings::Preferences;
use tessera_ui::accent::{
    AccentPalette, accent_code, accent_from_code, legible_user_accent, on_accent, parse_hex_rgb,
    report_system_accent, resolve_accent, swatch_hex, to_hex, user_accent,
};
use tessera_ui::hud::HudColor;
use tessera_ui::plugin::notify_accent;
use tessera_ui::toolkit::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};
use tessera_ui::wcag::contrast_ratio;

/// Minimum contrast of the accent against the surfaces it is drawn on (WCAG 2 non-text, 3:1).
const ACCENT_MIN_CONTRAST: f64 = 3.0;

fn f(rgb: [u8; 3]) -> [f64; 3] {
    rgb.map(f64::from)
}

/// WCAG 2 AA for text on an accent fill; `on_accent` meets it by choosing the better extreme.
const ON_ACCENT_MIN_CONTRAST: f64 = 4.5;
const SYSTEM: [u8; 3] = [0x11, 0x22, 0x33];
/// Extremes and mid-tones that stress both directions of the contrast rule.
const PICKS: [[u8; 3]; 8] = [
    [0, 0, 0],
    [255, 255, 255],
    [128, 128, 128],
    [255, 255, 0],
    [0, 0, 255],
    [0x33, 0x66, 0x99],
    [250, 250, 250],
    [0x24, 0x24, 0x24],
];

fn prefs(follow: bool, color: &str) -> Preferences {
    Preferences {
        accent_follow: follow,
        accent_color: color.to_owned(),
        ..Preferences::default()
    }
}

fn rgb(c: HudColor) -> [u8; 3] {
    [c.red, c.green, c.blue]
}

#[test]
fn the_accent_code_round_trips_and_refuses_strangers() {
    for accent in [
        None,
        Some([0, 0, 0]),
        Some([0x33, 0x66, 0x99]),
        Some([255; 3]),
    ] {
        assert_eq!(accent_from_code(accent_code(accent)), Some(accent));
    }
    for bad in [2 << 24, 1, 0x0200_0001, u32::MAX] {
        assert_eq!(accent_from_code(bad), None, "{bad:#x}");
    }
}

#[test]
fn a_provider_paints_the_user_accent_while_one_is_in_force() {
    let system = [1, 2, 3];
    assert_eq!(user_accent().unwrap_or(system), system);
    notify_accent(Some([9, 9, 9]));
    assert_eq!(user_accent().unwrap_or(system), [9, 9, 9]);
    notify_accent(None);
    assert_eq!(user_accent().unwrap_or(system), system);
}

#[test]
fn the_painted_user_accent_is_legible_in_the_scheme_asked() {
    notify_accent(Some([250, 250, 250]));
    let light = legible_user_accent(false).unwrap();
    assert!(contrast_ratio(f(light), f([0xfa, 0xfa, 0xfa])) >= ACCENT_MIN_CONTRAST);
    notify_accent(None);
    assert_eq!(legible_user_accent(true), None);
}

#[test]
fn the_swatch_shows_the_accent_in_force() {
    assert_eq!(swatch_hex(true, "#336699"), "");
    report_system_accent([1, 2, 3]);
    assert_eq!(
        swatch_hex(true, "#336699"),
        "#010203",
        "follow: the system accent"
    );
    assert_eq!(swatch_hex(false, ""), "#010203", "no colour stored");
    assert_eq!(swatch_hex(false, "blue"), "#010203", "invalid colour");
    assert_eq!(swatch_hex(false, "#ABCDEF"), "#abcdef");
}

#[test]
fn hex_round_trips() {
    for pick in PICKS {
        assert_eq!(parse_hex_rgb(&to_hex(pick)), Some(pick));
    }
}

#[test]
fn follow_empty_and_invalid_colours_resolve_to_the_system_accent() {
    for p in [
        prefs(true, "#336699"),
        prefs(false, ""),
        prefs(false, "blue"),
    ] {
        assert_eq!(resolve_accent(&p, SYSTEM), SYSTEM);
    }
    assert_eq!(
        resolve_accent(&prefs(false, "#336699"), SYSTEM),
        [0x33, 0x66, 0x99]
    );
}

#[test]
fn text_on_any_accent_fill_reaches_aa() {
    for r in (0..=255).step_by(51) {
        for g in (0..=255).step_by(51) {
            for b in (0..=255).step_by(51) {
                let fill = [r as u8, g as u8, b as u8];
                assert!(
                    contrast_ratio(f(on_accent(fill)), f(fill)) >= ON_ACCENT_MIN_CONTRAST,
                    "{fill:?}"
                );
            }
        }
    }
}

#[test]
fn every_accent_role_is_legible_in_both_schemes_for_any_pick() {
    for pick in PICKS {
        let palette = AccentPalette::new(&DefaultThemePalette, pick);
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            for role in [
                Color::Accent,
                Color::Focus,
                Color::Selection,
                Color::OverlayAccent,
            ] {
                let accent = rgb(palette.color(role, scheme));
                for surface in [Color::WindowBackground, Color::Card, Color::Field] {
                    let s = rgb(DefaultThemePalette.color(surface, scheme));
                    assert!(
                        contrast_ratio(f(accent), f(s)) >= ACCENT_MIN_CONTRAST,
                        "{pick:?} {role:?} on {surface:?} {scheme:?}"
                    );
                }
                for on in [Color::OnAccent, Color::OnSelection] {
                    assert!(
                        contrast_ratio(f(rgb(palette.color(on, scheme))), f(accent))
                            >= ON_ACCENT_MIN_CONTRAST,
                        "{pick:?} {on:?} {scheme:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_legible_pick_is_painted_as_picked_and_other_roles_are_untouched() {
    let pick = [0x33, 0x66, 0x99];
    let palette = AccentPalette::new(&DefaultThemePalette, pick);
    assert_eq!(rgb(palette.color(Color::Accent, ColorScheme::Light)), pick);
    for role in [
        Color::Text,
        Color::Danger,
        Color::WindowBackground,
        Color::Card,
    ] {
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            assert_eq!(
                palette.color(role, scheme),
                DefaultThemePalette.color(role, scheme)
            );
        }
    }
}

#[test]
fn an_illegible_pick_moves_toward_the_text_extreme_of_the_scheme() {
    let palette = AccentPalette::new(&DefaultThemePalette, [250, 250, 250]);
    let light = rgb(palette.color(Color::Accent, ColorScheme::Light));
    assert!(light[0] < 250, "darkened on light: {light:?}");
    let palette = AccentPalette::new(&DefaultThemePalette, [0x24, 0x24, 0x24]);
    let dark = rgb(palette.color(Color::Accent, ColorScheme::Dark));
    assert!(dark[0] > 0x24, "lightened on dark: {dark:?}");
}

fn labelled(palette: &AccentPalette<'_>, scheme: ColorScheme) -> ([u8; 3], [u8; 3]) {
    (
        rgb(palette.color(Color::Accent, scheme)),
        rgb(palette.color(Color::OnAccent, scheme)),
    )
}

#[test]
fn accent_label_shades_the_button_without_shading_focus() {
    let blue = [53, 132, 228];
    let palette = AccentPalette::new(&DefaultThemePalette, blue);
    assert_eq!(
        labelled(&palette, ColorScheme::Dark),
        ([45, 112, 194], [250, 250, 254])
    );
    assert_eq!(rgb(palette.color(Color::Focus, ColorScheme::Dark)), blue);
}

#[test]
fn accent_specs_resolve_again_after_a_report() {
    use tessera_ui::toolkit::names::ColorSpec;
    let ring = ColorSpec::role(Color::Focus);
    let selection = ColorSpec::role(Color::Selection);
    for pick in [[53, 132, 228], [30, 170, 70]] {
        report_system_accent(pick);
        for dark in [false, true] {
            let accent = tessera_ui::accent::accent_in_force(dark).unwrap();
            assert_eq!(rgb(ring.resolve(dark)), accent);
            assert_eq!(
                rgb(selection.resolve(dark)),
                tessera_ui::accent::accent_fill(accent).0
            );
        }
    }
}

fn expected_pair(accent: [u8; 3]) -> ([u8; 3], [u8; 3]) {
    let ink = [250, 250, 254];
    for percent in [100, 95, 90, 85, 80, 75] {
        let fill = accent.map(|c| (f64::from(c) * f64::from(percent) / 100.).round() as u8);
        if contrast_ratio(f(fill), f(ink)) >= 4.5 {
            return (fill, ink);
        }
    }
    (accent, [0; 3])
}

#[test]
fn accent_grid_and_system_colours_keep_labels_and_marks_legible() {
    let check = |pick| {
        let palette = AccentPalette::new(&DefaultThemePalette, pick);
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            let mark = rgb(palette.color(Color::Focus, scheme));
            let (fill, ink) = labelled(&palette, scheme);
            assert_eq!((fill, ink), expected_pair(mark), "{pick:?} {scheme:?}");
            assert!(contrast_ratio(f(fill), f(ink)) >= 4.5);
            for ground in [Color::WindowBackground, Color::Card, Color::Field] {
                assert!(contrast_ratio(f(mark), f(ground.srgb(scheme.is_dark()))) >= 3.);
            }
        }
    };
    for r in (0..=255).step_by(15) {
        for g in (0..=255).step_by(15) {
            for b in (0..=255).step_by(15) {
                check([r, g, b]);
            }
        }
    }
    // Every grey includes both neighbours of each transition between shade steps.
    for grey in 0..=255 {
        check([grey; 3]);
    }
    for hex in [
        "#3584e4", "#2190a4", "#3a944a", "#c88800", "#ed5b00", "#e62d42", "#d56199", "#9141ac",
        "#6f8396", "#3daee9", "#398ee7", "#145ba6", "#007aff", "#0a84ff", "#5856d6", "#af52de",
        "#ff2d55", "#ff3b30", "#ff9500", "#ffcc00", "#34c759", "#8e8e93", "#005fb8", "#60cdff",
        "#0078d4", "#5865f2",
    ] {
        check(parse_hex_rgb(hex).unwrap());
    }
}
