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

#[rstest::rstest]
#[case::preview(false, "preview")]
#[case::overlay(true, "overlay")]
fn filled_roles_start_from_the_raw_accent(#[case] dark: bool, #[case] role: &str) {
    use tessera_ui::accent::accent_fill;
    use tessera_ui::preview::{PaletteRole, PreviewColor};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::names::ColorSpec;

    let raw = if dark { [0; 3] } else { [255; 3] };
    let previous = user_accent();
    notify_accent(Some(raw));
    let actual = if role == "preview" {
        let drawn = DrawnValues::DEFAULT.with_accent_in_force();
        let PreviewColor(r, g, b) = drawn.light.preview.color(PaletteRole::AccentFill);
        [r, g, b]
    } else {
        rgb(ColorSpec::role(Color::OverlayAccent).resolve(dark))
    };
    notify_accent(previous);
    let expected = if role == "preview" {
        accent_fill(raw).0
    } else {
        tessera_ui::accent::layout_card_fill(raw)
    };
    assert_eq!(actual, expected, "{role}");
}

#[rstest::rstest]
#[case::gnome_dark_face([53, 132, 228], true, true, [[0; 3]; 3], [45, 112, 194])]
#[case::appkit_dark_face([10, 132, 255], true, true, [[0; 3]; 3], [9, 112, 217])]
#[case::gnome_light_text([53, 132, 228], false, false, [[250, 250, 251], [255; 3], [235, 235, 237]], [37, 92, 160])]
#[case::appkit_light_text([0, 122, 255], false, false, [[236; 3], [245; 3], [222, 222, 223]], [0, 79, 166])]
fn stock_accent_paint_matches_the_reference(
    #[case] system: [u8; 3],
    #[case] dark: bool,
    #[case] face: bool,
    #[case] grounds: [[u8; 3]; 3],
    #[case] expected: [u8; 3],
) {
    use tessera_ui::accent::{AccentPaint, raw_accent_in_force};

    report_system_accent(system);
    let [window, card, sidebar] = grounds;
    let paint = AccentPaint::in_preferences(
        raw_accent_in_force(dark).unwrap(),
        dark,
        window,
        card,
        sidebar,
    );
    let actual = if face {
        let palette = AccentPalette::new(&DefaultThemePalette, system);
        assert_eq!(palette.labelled().0, expected, "shared face for {system:?}");
        let fill = tessera_ui::toolkit::names::ColorSpec::role(Color::Selection);
        assert_eq!(
            rgb(fill.resolve(dark)),
            expected,
            "resolved face for {system:?}"
        );
        paint.action(true).0
    } else {
        paint.text()
    };
    assert!(
        actual
            .into_iter()
            .zip(expected)
            .all(|(a, b)| a.abs_diff(b) <= 2),
        "expected {expected:?}, drew {actual:?}"
    );
}

#[test]
fn a_mixed_palette_maximizes_the_worst_accent_text_contrast() {
    let accent = [53, 132, 228];
    let window = [250; 3];
    let card = [10; 3];
    let sidebar = [244; 3];
    let paint =
        tessera_ui::accent::AccentPaint::in_preferences(accent, false, window, card, sidebar);
    let tint = |ground: [u8; 3]| {
        std::array::from_fn(|i| {
            ((84 * u32::from(ground[i]) + 16 * u32::from(accent[i]) + 50) / 100) as u8
        })
    };
    let grounds = [
        window,
        card,
        sidebar,
        tint(window),
        tint(card),
        tint(sidebar),
    ];
    let worst = |ink| {
        grounds
            .into_iter()
            .map(|g| contrast_ratio(f(ink), f(g)))
            .fold(f64::INFINITY, f64::min)
    };
    let actual = worst(paint.text());
    for grey in 0..=255 {
        assert!(
            actual >= worst([grey; 3]),
            "ink {:?} loses to grey {grey} across the palette",
            paint.text()
        );
    }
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

#[test]
fn accent_label_shades_the_button_without_shading_focus() {
    let blue = [53, 132, 228];
    let palette = AccentPalette::new(&DefaultThemePalette, blue);
    let mark = tessera_ui::accent::painted_accent(blue, true);
    assert_eq!(palette.labelled(), expected_pair(blue));
    assert_eq!(rgb(palette.color(Color::Focus, ColorScheme::Dark)), mark);
    assert_eq!(
        tessera_ui::accent::accent_fill(blue),
        ([45, 112, 194], [250, 250, 254])
    );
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
                tessera_ui::accent::accent_fill(pick).0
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
    use tessera_ui::accent::{accent_fill, legible_accent, legible_text};
    // Window and card grounds in the light and dark reference appearances.
    let grounds = [
        [[0xfafafb, 0xffffff], [0x222226, 0x343437]],
        [[0xeff0f1, 0xfcfcfc], [0x202326, 0x141618]],
        [[0xcecece, 0xfcfcfc], [0x3b3e3f, 0x2d2e30]],
        [[0xececec, 0xf5f5f5], [0x1e1e1e, 0x292929]],
        [[0xf3f3f3, 0xfbfbfb], [0x202020, 0x2b2b2b]],
        [[0xffffff, 0xf5f5f5], [0x2b2d31, 0x323539]],
    ];
    let check = |pick| {
        let (solid, label) = accent_fill(pick);
        assert_eq!((solid, label), expected_pair(pick));
        assert!(contrast_ratio(f(solid), f(label)) >= 4.5);
        let palette = AccentPalette::new(&DefaultThemePalette, pick);
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            for pair in grounds {
                let surfaces = pair[usize::from(scheme.is_dark())].map(|hex: u32| {
                    let [_, r, g, b] = hex.to_be_bytes();
                    [r, g, b]
                });
                let edge = legible_accent(pick, &surfaces, scheme);
                let text = legible_text(pick, &surfaces, scheme);
                for surface in surfaces {
                    let paint =
                        tessera_ui::accent::AccentPaint::new(pick, scheme.is_dark(), surface);
                    assert_eq!(paint.action(true), (solid, label));
                    assert!(contrast_ratio(f(paint.mark()), f(surface)) >= 3.);
                    assert!(contrast_ratio(f(paint.text()), f(surface)) >= 4.5);
                    let (tint, ink) = paint.tag();
                    assert!(contrast_ratio(f(ink), f(tint)) >= 4.5);
                    // The tint of a tag is also the ground of a chosen row.
                    assert!(contrast_ratio(f(paint.text()), f(tint)) >= 4.5);
                    assert!(contrast_ratio(f(edge), f(surface)) >= 3.);
                    assert!(contrast_ratio(f(text), f(surface)) >= 4.5);
                }
            }
            let mark = rgb(palette.color(Color::Focus, scheme));
            let (fill, ink) = palette.labelled();
            assert_eq!((fill, ink), expected_pair(pick), "{pick:?} {scheme:?}");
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
        // Adwaita, Breeze, Greybird and the iced default.
        "#3584e4", "#2190a4", "#3a944a", "#c88800", "#ed5b00", "#e62d42", "#d56199", "#9141ac",
        "#6f8396", "#3daee9", "#1abc9c", "#27ae60", "#fdbc4b", "#f67400", "#da4453", "#9b59b6",
        "#2980b9", "#398ee7", "#145ba6", "#5865f2", // AppKit light and dark.
        "#007aff", "#0a84ff", "#5856d6", "#5e5ce6", "#af52de", "#bf5af2", "#ff2d55", "#ff375f",
        "#ff3b30", "#ff453a", "#ff9500", "#ff9f0a", "#ffcc00", "#ffd60a", "#34c759", "#30d158",
        "#8e8e93", // Fluent defaults and the system colour picker.
        "#005fb8", "#60cdff", "#ffb900", "#ff8c00", "#f7630c", "#ca5010", "#da3b01", "#ef6950",
        "#d13438", "#ff4343", "#e74856", "#e81123", "#ea005e", "#c30052", "#e3008c", "#bf0077",
        "#c239b3", "#9a0089", "#0078d4", "#0063b1", "#8e8cd8", "#6b69d6", "#8764b8", "#744da9",
        "#b146c2", "#881798", "#0099bc", "#2d7d9a", "#00b7c3", "#038387", "#00b294", "#018574",
        "#00cc6a", "#10893e", "#7a7574", "#5d5a58", "#68768a", "#515c6b", "#567c73", "#486860",
        "#498205", "#107c10", "#767676", "#4c4a48", "#69797e", "#4a5459", "#647c64", "#525e54",
        "#847545", "#7e735f",
    ] {
        check(parse_hex_rgb(hex).unwrap());
    }
}

#[test]
fn accent_disabled_action_composites_both_channels_at_half_opacity() {
    let paint = tessera_ui::accent::AccentPaint::new([0; 3], false, [200; 3]);
    assert_eq!(paint.action(true), ([0; 3], [250, 250, 254]));
    assert_eq!(paint.action(false), ([100; 3], [225, 225, 227]));
}

#[test]
fn accent_small_text_and_marks_have_distinct_thresholds() {
    let paint = tessera_ui::accent::AccentPaint::new([140; 3], false, [255; 3]);
    assert_eq!(paint.mark(), [140; 3]);
    assert!(contrast_ratio(f(paint.text()), [255.; 3]) >= 4.5);
    assert_ne!(paint.text(), paint.mark());
}

#[test]
fn accent_tag_text_reads_on_the_composited_custom_ground() {
    for (dark, ground) in [(false, [221, 231, 241]), (true, [40, 50, 60])] {
        let paint = tessera_ui::accent::AccentPaint::new([53, 132, 228], dark, ground);
        let (tint, ink) = paint.tag();
        assert_ne!(tint, ground);
        assert!(contrast_ratio(f(ink), f(tint)) >= 4.5);
    }
}

#[test]
fn accent_roles_keep_native_selection_grounds_separate_from_solid_actions() {
    let accent = [53, 132, 228];
    let ground = [208, 219, 230];
    let paint = tessera_ui::accent::AccentPaint::new(accent, false, ground);
    assert_eq!(paint.solid_role(Color::Selection), expected_pair(accent).0);
    assert_eq!(
        paint.solid_role(Color::OnSelection),
        expected_pair(accent).1
    );
    assert_eq!(paint.tinted_role(Color::Selection), ground);
    assert_eq!(paint.tinted_role(Color::OnSelection), paint.text());
}

#[test]
fn accent_custom_ground_can_be_opposite_to_the_window_scheme() {
    for (dark, ground) in [(false, [12; 3]), (true, [245; 3])] {
        let paint = tessera_ui::accent::AccentPaint::new(ground, dark, ground);
        assert!(contrast_ratio(f(paint.text()), f(ground)) >= 4.5);
        assert!(contrast_ratio(f(paint.mark()), f(ground)) >= 3.0);
    }
}

#[test]
fn accent_before_a_windows_report_uses_the_fluent_scheme() {
    use tessera_ui::accent::windows_accent;
    assert_eq!(windows_accent(false), [0, 95, 184]);
    assert_eq!(windows_accent(true), [96, 205, 255]);
    notify_accent(Some([205, 77, 32]));
    for dark in [false, true] {
        assert_eq!(
            Some(windows_accent(dark)),
            tessera_ui::accent::accent_in_force(dark)
        );
    }
    notify_accent(None);
}

#[test]
fn accent_washes_start_with_the_mark_before_action_shading() {
    use tessera_ui::accent::solid_base;
    use tessera_ui::toolkit::names::ColorSpec;
    let solid = ColorSpec::role(Color::Accent);
    assert_eq!(solid_base(solid), Color::Accent);
    assert_eq!(solid_base(solid.alpha(15)), Color::Focus);
    assert_eq!(solid_base(ColorSpec::role(Color::Card)), Color::Card);
}
