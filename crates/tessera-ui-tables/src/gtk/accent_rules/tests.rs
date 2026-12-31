// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::wcag::contrast_ratio;

#[test]
fn a_free_permission_level_shows_its_tray_and_reads_on_every_ground() {
    for dark in [false, true] {
        let card = Color::Card.srgb(dark);
        let window = if dark { [90; 3] } else { [206; 3] };
        // Reads on the card, but not on the window.
        let text = if dark { [150; 3] } else { [110; 3] };
        let paint = AccentPaint::new([53, 132, 228], dark, card);
        let css = preference_rules(
            "window",
            "button",
            paint,
            text,
            text,
            &level_grounds(window, card, text, dark),
        );
        let free = "button.permission-level:not(:checked) {";
        assert!(
            css.contains(&format!(
                "{free} background-image: none; background-color: transparent;"
            )),
            "the level covers its tray: {css}"
        );
        let ink = declared(&css, free, "; color:");
        for ground in [window, card] {
            let ratio = contrast_ratio(ink.map(f64::from), ground.map(f64::from));
            assert!(ratio >= 4.5, "{ink:?} on {ground:?} dark={dark}: {ratio}");
        }
    }
}

/// Greybird against the scheme the person chose: its window, card and text.
fn against(dark: bool) -> [[u8; 3]; 3] {
    if dark {
        [[206; 3], [252; 3], [60; 3]]
    } else {
        [[59, 62, 63], [45, 46, 48], [238, 238, 236]]
    }
}

#[test]
fn secondary_text_reads_when_the_theme_is_against_the_scheme() {
    let mut weak = Vec::new();
    for dark in [false, true] {
        let [window, card, text] = against(dark);
        let paint = AccentPaint::new([53, 132, 228], dark, card);
        let grounds = secondary_grounds(window, card, text, dark);
        let muted = Color::SecondaryText.srgb(dark);
        for (high, wanted) in [(false, 4.5), (true, 7.0)] {
            let ink = paint.secondary(muted, high, &grounds);
            for painted in painted_grounds(window, card, text) {
                let ratio = contrast_ratio(ink.map(f64::from), painted.map(f64::from));
                if ratio < wanted {
                    weak.push(format!(
                        "secondary {ink:?} on {painted:?} dark={dark} high={high}: {ratio:.2}"
                    ));
                }
            }
        }
    }
    assert!(weak.is_empty(), "{weak:#?}");
}

/// Window, card, the sidebars of Xfce and of plain GTK, the insets on both, the card of plain GTK
/// in the dark.
fn painted_grounds(window: [u8; 3], card: [u8; 3], text: [u8; 3]) -> [[u8; 3]; 7] {
    [
        window,
        card,
        window.map(|c| (f64::from(c) * 1.07).round() as u8),
        composite(text, window, 0.03),
        composite(text, window, 0.05),
        composite(text, card, 0.05),
        composite(text, window, 0.06),
    ]
}

#[test]
fn the_marks_stand_out_when_the_theme_is_against_the_scheme() {
    let mut weak = Vec::new();
    for dark in [false, true] {
        let [window, card, text] = against(dark);
        let css = theme_mark_rules("window", window, card, text, dark);
        let mut selectors = vec![
            ".tessera-banner-info .tessera-notice-icon",
            "label.tessera-seal",
            ".tessera-health-card.tessera-level-warning drawingarea",
            ".tessera-health-card.tessera-level-success drawingarea",
            ".tessera-health-card.tessera-level-failure drawingarea",
            ".tessera-banner.tessera-banner-success .tessera-notice-icon",
        ];
        // In the dark a failure has a band of the scheme, and a warning has one in both schemes.
        let failure = ".tessera-banner.tessera-drawn-failure .tessera-notice-icon";
        assert_eq!(css.contains(failure), !dark, "{css}");
        assert!(!css.contains(".tessera-banner-warning"), "{css}");
        if !dark {
            selectors.push(failure);
        }
        for selector in selectors {
            let mark = declared(&css, selector, "color:");
            for painted in painted_grounds(window, card, text) {
                let ratio = contrast_ratio(mark.map(f64::from), painted.map(f64::from));
                if ratio < 3.0 {
                    weak.push(format!(
                        "mark {mark:?} of {selector} on {painted:?} dark={dark}: {ratio:.2}"
                    ));
                }
            }
        }
        let [window, card, text] = against(!dark);
        assert_eq!(theme_mark_rules("window", window, card, text, dark), "");
    }
    assert!(weak.is_empty(), "{weak:#?}");
}

#[test]
fn a_theme_against_the_scheme_keeps_its_own_surfaces() {
    for dark in [false, true] {
        let [window, ..] = against(dark);
        assert_eq!(
            fallback_surfaces(window, dark),
            ["@theme_bg_color", "@theme_base_color", "@theme_base_color"]
        );
        let [follows, ..] = against(!dark);
        let scheme = [Color::WindowBackground, Color::Field, Color::Card];
        assert_eq!(
            fallback_surfaces(follows, dark),
            scheme.map(|role| to_hex(role.srgb(dark)))
        );
    }
}

/// The trays that the GTK looks lay behind the levels, and the two grounds around them.
fn trays(window: [u8; 3], card: [u8; 3], text: [u8; 3], tint: f64) -> [[u8; 3]; 5] {
    let shade = |factor: f64| window.map(|c| (f64::from(c) * factor).round().min(255.0) as u8);
    [
        window,
        card,
        shade(1.07),
        shade(0.99),
        tessera_ui::wcag::composite(text, card, tint),
    ]
}

fn declared(css: &str, selector: &str, property: &str) -> [u8; 3] {
    let (_, rule) = css.split_once(selector).unwrap();
    let (rule, _) = rule.split_once('}').unwrap();
    let (_, value) = rule
        .split_once(property)
        .unwrap_or_else(|| panic!("no {property} in {rule}"));
    let (_, value) = value.split_once('#').unwrap();
    tessera_ui::accent::parse_hex_rgb(&format!("#{}", &value[..6])).unwrap()
}

#[test]
fn a_theme_against_the_scheme_keeps_its_free_levels_readable() {
    for dark in [false, true] {
        // The theme names window, card and text; the sidebar comes from the scheme.
        let [window, card, text] = if dark {
            [[206; 3], [255; 3], [60; 3]]
        } else {
            [[59, 62, 63], [45, 46, 48], [238, 238, 236]]
        };
        let sidebar = Color::Sidebar.srgb(dark);
        let paint = AccentPaint::in_preferences([53, 132, 228], dark, window, card, sidebar);
        let grounds = level_grounds(window, card, text, dark);
        let css = preference_rules("window", "button", paint, text, text, &grounds);
        let ink = declared(&css, "button.permission-level:not(:checked) {", "; color:");
        for tray in trays(window, card, text, 0.08) {
            let ratio = contrast_ratio(ink.map(f64::from), tray.map(f64::from));
            assert!(ratio >= 4.5, "{ink:?} on {tray:?} dark={dark}: {ratio}");
        }
    }
}

#[test]
fn the_chosen_level_stands_out_from_every_tray_in_every_accent() {
    let steps = [0, 51, 102, 153, 204, 255];
    let accents = steps
        .iter()
        .flat_map(|&r| steps.iter().flat_map(move |&g| steps.map(|b| [r, g, b])))
        .chain([[53, 132, 228], [45, 112, 194], [230, 97, 0], [20, 91, 166]]);
    for accent in accents {
        for dark in [false, true] {
            let xfce = |role| crate::gtk::XfceGreybird::rgb(role, dark);
            for role in [
                &|role: Color| role.srgb(dark),
                &xfce as &dyn Fn(Color) -> [u8; 3],
            ] {
                let [window, card, sidebar, text] = [
                    Color::WindowBackground,
                    Color::Card,
                    Color::Sidebar,
                    Color::Text,
                ]
                .map(role);
                let paint = AccentPaint::in_preferences(accent, dark, window, card, sidebar);
                let grounds = level_grounds(window, card, text, dark);
                let css = preference_rules("window", "button", paint, text, text, &grounds);
                let chosen = "button.permission-level:checked {";
                assert_eq!(
                    declared(&css, chosen, "background-color:"),
                    paint.action(true).0,
                    "the accent stays the fill"
                );
                let mark = declared(&css, chosen, "box-shadow: inset");
                for tray in trays(window, card, text, if dark { 0.08 } else { 0.06 }) {
                    let ratio = contrast_ratio(mark.map(f64::from), tray.map(f64::from));
                    assert!(
                        ratio >= 3.0,
                        "{accent:?} marked {mark:?} on {tray:?} dark={dark}: {ratio}"
                    );
                }
            }
        }
    }
}
