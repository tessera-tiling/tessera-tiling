// SPDX-License-Identifier: GPL-3.0-or-later
//! Every text and every mark of a level on every ground that a GTK look paints under it: themes,
//! chosen schemes and contrast. A failed run prints the whole table.
use super::*;
use tessera_ui::wcag::contrast_ratio;

/// A theme: its window, its view and its text, and the card and the sidebar that libadwaita adds.
struct Theme {
    name: &'static str,
    /// `None` for a theme that names no colour: every reader then takes the core's.
    named: Option<[[u8; 3]; 3]>,
    /// libadwaita changes its colours with the chosen scheme, so it is never against it.
    adwaita: Option<[[u8; 3]; 2]>,
}

const fn theme(name: &'static str, window: [u8; 3], view: [u8; 3], text: [u8; 3]) -> Theme {
    Theme {
        name,
        named: Some([window, view, text]),
        adwaita: None,
    }
}

const THEMES: [Theme; 12] = [
    theme("GTK", [246, 245, 244], [255; 3], [46, 52, 54]),
    theme("GTK dark", [53; 3], [45; 3], [238, 238, 236]),
    Theme {
        // The text has 80 percent of its colour.
        adwaita: Some([[255; 3], [235, 235, 237]]),
        ..theme("Adwaita", [250, 250, 251], [255; 3], [50, 50, 55])
    },
    Theme {
        adwaita: Some([[52, 52, 55], [46, 46, 50]]),
        ..theme("Adwaita dark", [34, 34, 38], [29, 29, 32], [255; 3])
    },
    theme("Greybird", [206; 3], [252; 3], [60; 3]),
    theme("Greybird dark", [59, 62, 63], [45, 46, 48], [238, 238, 236]),
    theme("HighContrast", [253, 253, 252], [255; 3], [39, 44, 46]),
    theme("HighContrastInverse", [48; 3], [45; 3], [243, 243, 241]),
    theme("white card", [206; 3], [255; 3], [60; 3]),
    theme("white text", [59, 62, 63], [45, 46, 48], [255; 3]),
    theme("near black", [16; 3], [24; 3], [230; 3]),
    Theme {
        name: "no names",
        named: None,
        adwaita: None,
    },
];

/// A CSS colour of the rules, with the names that they use.
fn paint(value: &str, names: &[(&str, [u8; 3])]) -> [u8; 3] {
    let value = value.trim();
    if let Some(parts) = value.strip_prefix("mix(") {
        let parts: Vec<_> = parts.trim_end_matches(')').split(',').collect();
        let [ground, over] = [parts[0], parts[1]].map(|part| paint(part, names));
        return composite(over, ground, parts[2].trim().parse().unwrap());
    }
    names
        .iter()
        .find(|(name, _)| *name == value)
        .map(|(_, color)| *color)
        .or_else(|| tessera_ui::accent::parse_hex_rgb(value))
        .unwrap_or_else(|| panic!("no colour {value}"))
}

/// The value of `property` in the last rule for `selector`, which wins in the window.
fn declared<'a>(css: &'a str, selector: &str, property: &str) -> Option<&'a str> {
    css.lines().rev().find_map(|line| {
        let (selectors, rule) = line.split_once('{')?;
        let found = selectors
            .split(',')
            .any(|one| one.trim() == format!("window {selector}"));
        let (_, value) = rule.split_once(property)?;
        found.then(|| value.split([';', '}']).next().unwrap())
    })
}

/// The name of an ink and its ground, both colours, and the contrast that they need.
type Cell = (String, [u8; 3], [u8; 3], f64);

fn cells(theme: &Theme, dark: bool, high: bool) -> (Vec<Cell>, Vec<String>) {
    let high = high || theme.name.starts_with("HighContrast");
    let theme = if theme.adwaita.is_some() {
        // Libadwaita's style manager changes the theme when Tessera requests another scheme.
        &THEMES[if dark { 3 } else { 2 }]
    } else {
        theme
    };
    let core = [Color::WindowBackground, Color::Card, Color::Text].map(|role| role.srgb(dark));
    let [window, view, text] = theme.named.unwrap_or(core);
    let names = [
        ("@theme_bg_color", window),
        ("@theme_base_color", view),
        ("@theme_fg_color", text),
    ];
    let [window_name, _, card_name] =
        fallback_surfaces(window, dark).map(|value| paint(&value, &names));
    let tint = |ground, share| composite(text, ground, share);
    let raised = if dark {
        tint(window, 0.06)
    } else {
        window_name
    };
    let grounds = if let Some([card, sidebar]) = theme.adwaita {
        vec![
            ("window", window),
            ("view", view),
            ("card", card),
            ("sidebar", sidebar),
            ("inset", tint(card, 0.05)),
            ("selected area", tint(window, 0.12)),
        ]
    } else {
        vec![
            ("window", window),
            ("view", view),
            ("banner", card_name),
            ("card", raised),
            (
                "card in a group",
                if dark { tint(raised, 0.06) } else { raised },
            ),
            ("sidebar", tint(window, 0.03)),
            ("Xfce sidebar", shade(window, 1.07)),
            ("inset", tint(card_name, 0.05)),
            ("inset on the view", tint(view, 0.05)),
            ("selected area", tint(window, 0.12)),
        ]
    };
    let paint_of_accent = AccentPaint::new([53, 132, 228], dark, view);
    let muted = Color::SecondaryText.srgb(dark);
    let secondary =
        paint_of_accent.secondary(muted, high, &secondary_grounds(window, view, text, dark));
    let mut cells = Vec::new();
    let mut not_proven = Vec::new();
    let text_ratio = if high { 7.0 } else { 4.5 };
    let contrast = contrast_rules("window", window, view, text, dark);
    let high_ink = paint(declared(&contrast, "label", "color:").unwrap(), &names);
    let error = theme_mark_rules("window", window, view, text, dark);
    let refused = paint(declared(&error, "image.error", "color:").unwrap(), &names);
    for (name, ground) in grounds {
        cells.push((
            format!("text on {name}"),
            if high { high_ink } else { text },
            ground,
            text_ratio,
        ));
        // Contrast rules remain loaded when the accent rules are absent.
        let ink = if high { high_ink } else { secondary };
        cells.push((format!("secondary on {name}"), ink, ground, text_ratio));
        if theme.adwaita.is_some() {
            not_proven.push(format!("refused icon on {name}"));
        } else {
            cells.push((format!("refused icon on {name}"), refused, ground, 3.0));
        }
        if high {
            let line = paint(
                declared(&contrast, ".tessera-drawn-card", "border-color:").unwrap(),
                &names,
            );
            cells.push((format!("line on {name}"), line, ground, 3.0));
        }
    }
    if theme.adwaita.is_some() {
        for percent in [0, 18] {
            for (level, _, _) in LEVEL_MARKS {
                not_proven.push(format!("text on {level:?} banner {percent}%"));
                not_proven.push(format!("icon on {level:?} banner {percent}%"));
                not_proven.push(format!("icon on {level:?} card"));
                if level != Level::Warning {
                    not_proven.push(format!("icon on {level:?} view"));
                }
            }
            not_proven.extend([
                "icon on Success line".to_owned(),
                "icon on Info line".to_owned(),
                format!("text on Info banner {percent}%"),
                format!("icon on Info banner {percent}%"),
            ]);
        }
        return (cells, not_proven);
    }
    let names = [
        &names[..],
        &[
            ("@window_bg_color", window_name),
            ("@card_bg_color", card_name),
        ],
    ]
    .concat();
    for percent in [0, 18] {
        let css = level_mark_rules("window", dark, percent)
            + &theme_mark_rules("window", window, view, text, dark);
        for (level, class, health) in LEVEL_MARKS {
            let role = DrawnValues::gtk_plain_mark(level, dark).unwrap().0;
            let fill = if level == Level::Success {
                0.0
            } else {
                f64::from(percent) / 100.0
            };
            let banner = format!(".tessera-banner.{class}");
            let band = declared(
                &css,
                &format!("{banner}:not(.tessera-status-line)"),
                "background-color:",
            )
            .map_or_else(
                || composite(role.srgb(dark), card_name, fill),
                |value| paint(value, &names),
            );
            let label = if high {
                let scope = if percent == 18 {
                    ":not(.tessera-adw).tessera-xfce"
                } else {
                    ":not(.tessera-adw)"
                };
                let css = contrast_rules("window", window, view, text, dark)
                    .replace(&format!("window{scope} "), "window ");
                paint(
                    declared(
                        &css,
                        &format!("{banner}:not(.tessera-status-line) label"),
                        "color:",
                    )
                    .unwrap(),
                    &names,
                )
            } else {
                declared(&css, &format!("{banner} label"), "color:")
                    .map_or(text, |value| paint(value, &names))
            };
            let icon = declared(&css, &format!("{banner} .tessera-notice-icon"), "color:")
                .or_else(|| declared(&css, &format!(".{class} .tessera-notice-icon"), "color:"))
                .map(|value| paint(value, &names))
                .unwrap();
            cells.push((
                format!("text on {level:?} banner {percent}%"),
                label,
                band,
                text_ratio,
            ));
            cells.push((
                format!("icon on {level:?} banner {percent}%"),
                icon,
                band,
                3.0,
            ));
            let health = format!(".tessera-health-card.{health}");
            let mark = paint(
                declared(&css, &format!("{health} image"), "color:").unwrap(),
                &names,
            );
            let own =
                declared(&css, &health, "background-color:").map(|value| paint(value, &names));
            let grounds = own.map_or(vec![("card", raised), ("view", view)], |own| {
                vec![("card", own)]
            });
            for (name, ground) in grounds {
                cells.push((format!("icon on {level:?} {name}"), mark, ground, 3.0));
            }
        }
        let accent = Color::Accent.srgb(dark);
        let band = composite(accent, card_name, f64::from(percent) / 100.0);
        let info = declared(&css, ".tessera-banner-info .tessera-notice-icon", "color:")
            .map_or(accent, |value| paint(value, &names));
        // Without a box a success and an info stand on the window.
        let line = ".tessera-banner-success.tessera-status-line .tessera-notice-icon";
        let plain = ".tessera-banner.tessera-banner-success .tessera-notice-icon";
        let success = declared(&css, line, "color:")
            .or_else(|| declared(&css, plain, "color:"))
            .map_or(Color::Success.srgb(dark), |value| paint(value, &names));
        cells.push(("icon on Success line".to_owned(), success, window, 3.0));
        cells.push(("icon on Info line".to_owned(), info, window, 3.0));
        let label = if high {
            let scope = if percent == 18 {
                ":not(.tessera-adw).tessera-xfce"
            } else {
                ":not(.tessera-adw)"
            };
            let css = contrast.replace(&format!("window{scope} "), "window ");
            paint(
                declared(
                    &css,
                    ".tessera-banner.tessera-banner-info:not(.tessera-status-line) label",
                    "color:",
                )
                .unwrap(),
                &names,
            )
        } else {
            text
        };
        cells.push((
            format!("text on Info banner {percent}%"),
            label,
            band,
            text_ratio,
        ));
        cells.push((format!("icon on Info banner {percent}%"), info, band, 3.0));
    }
    (cells, not_proven)
}

#[test]
fn every_text_and_icon_reads_on_every_ground_of_every_theme() {
    let mut weak = Vec::new();
    let (mut checked, mut excluded) = (0, 0);
    for theme in &THEMES {
        let own = theme
            .named
            .is_some_and(|[window, ..]| on_accent(window) == [255; 3]);
        for (chosen, dark) in [("System", own), ("Light", false), ("Dark", true)] {
            for high in [false, true] {
                let (cells, not_proven) = cells(theme, dark, high);
                for cell in not_proven {
                    excluded += 1;
                    println!(
                        "excluded | {cell} | {} | {chosen} | high={high} | NOT PROVEN | native libadwaita colour is not realized by the plain GTK rules",
                        theme.name
                    );
                }
                for (cell, ink, ground, wanted) in cells {
                    checked += 1;
                    let ratio = contrast_ratio(ink.map(f64::from), ground.map(f64::from));
                    let line = format!(
                        "{cell} | {} | {chosen} | high={high} | {ink:?} on {ground:?} | {ratio:.2} | {wanted}",
                        theme.name
                    );
                    println!("cell | {line}");
                    if ratio < wanted {
                        weak.push(format!("weak {line}"));
                    }
                }
            }
        }
    }
    println!("coverage | checked={checked} | excluded={excluded} | excluded cells are NOT PROVEN");
    assert!(weak.is_empty(), "{} weak cells: {weak:#?}", weak.len());
}
