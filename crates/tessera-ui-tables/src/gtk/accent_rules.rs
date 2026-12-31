// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK translation of the shared preference accent paint.
use super::XfceGreybird;
use super::chrome::{RING_OUTLINE, TINT, TINT_INSET, TINT_SIDEBAR};
use tessera_ui::accent::{AccentPaint, on_accent, to_hex};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::focus_ring::{Ringed, WIDTH};
use tessera_ui::toolkit::names::Color;
use tessera_ui::wcag::composite;

/// Rules for labels and actions.
pub fn label_rules(w: &str, accent: [u8; 3], paint: AccentPaint) -> String {
    let (fill, ink) = paint.action(true);
    let (tint, tag) = paint.tag();
    let [a, fill, ink, tint, tag, text, edge] =
        [accent, fill, ink, tint, tag, paint.text(), paint.mark()].map(to_hex);
    format!(
        "{w} {{ --accent-color: {a}; --accent-bg-color: {fill}; --accent-fg-color: {ink}; }}\n\
{w} button.suggested-action:not(:disabled) {{ background-image: none; background-color: {fill}; color: {ink}; }}\n\
{w} button.suggested-action:not(:disabled) label {{ color: {ink}; }}\n\
{w} .tessera-pill-effect, {w} .tessera-tag-brand {{ background-color: {tint}; color: {tag}; border-color: {edge}; }}\n\
{w} .tessera-pill-brand, {w} .tessera-pill-here, {w} .tessera-area-brand {{ color: {text}; border-color: {edge}; }}\n\
{w} .tessera-brand-small, {w} .tessera-info-accent, {w} button.tessera-add-row, {w} button.tessera-add-row label, {w} button.tessera-add-row image,\n\
{w} button.link, {w} button.link label {{ color: {text}; }}\n"
    )
}

/// Whether the theme draws the scheme the window shows. The person can choose the other one, and the
/// theme stays: the core's colours of the scheme then stand on no ground of the window.
fn theme_follows(window: [u8; 3], dark: bool) -> bool {
    (on_accent(window) == [255; 3]) == dark
}

/// The window, the field and the card where the theme does not name them, as CSS colours. The text
/// on them is the text of the theme, so a theme against the scheme gives its own grounds.
pub fn fallback_surfaces(window: [u8; 3], dark: bool) -> [String; 3] {
    if theme_follows(window, dark) {
        [Color::WindowBackground, Color::Field, Color::Card].map(|role| to_hex(role.srgb(dark)))
    } else {
        ["@theme_bg_color", "@theme_base_color", "@theme_base_color"].map(str::to_owned)
    }
}

/// The sidebar that text in the accent stands on. GTK has no name for it.
pub fn sidebar_ground(window: [u8; 3], text: [u8; 3], dark: bool) -> [u8; 3] {
    if theme_follows(window, dark) {
        Color::Sidebar.srgb(dark)
    } else {
        composite(text, window, TINT_SIDEBAR)
    }
}

/// Every ground of a secondary label: the window, the card, the sidebar of each GTK look, the card
/// that plain GTK tints in the dark, and an inset.
pub fn secondary_grounds(
    window: [u8; 3],
    card: [u8; 3],
    text: [u8; 3],
    dark: bool,
) -> [[u8; 3]; 6] {
    [
        window,
        card,
        sidebar_ground(window, text, dark),
        shade(window, DesignValues::XFCE_SIDEBAR_SHADE),
        composite(text, window, TINT),
        composite(text, card, TINT_INSET),
    ]
}

// shortcut: GTK shades the saturation too, which matters once a theme has a vivid window.
fn shade(color: [u8; 3], factor: f64) -> [u8; 3] {
    color.map(|c| (f64::from(c) * factor).round().min(255.0) as u8)
}

/// The grounds a permission level stands on: the window, the card and the trays that the GTK looks
/// lay on them, the button face of Xfce and the wash of GNOME.
pub fn level_grounds(window: [u8; 3], card: [u8; 3], text: [u8; 3], dark: bool) -> [[u8; 3]; 5] {
    let (top, bottom) = XfceGreybird::SEGMENT_REST_SHADES;
    let wash = DesignValues::adwaita_field_tint(dark);
    [
        window,
        card,
        shade(window, f64::from(top)),
        shade(window, f64::from(bottom)),
        composite(text, card, wash),
    ]
}

/// The outline of a chosen permission level. An inset shadow leaves `outline` to the focus ring.
pub fn level_outline(color: &str) -> String {
    let width = DesignValues::LEVEL_OUTLINE_PX;
    format!("box-shadow: inset 0 0 0 {width}px {color};")
}

/// Rules for permission controls and secondary labels. `grounds` are the [`level_grounds`].
pub fn preference_rules(
    w: &str,
    level: &str,
    paint: AccentPaint,
    text: [u8; 3],
    secondary: [u8; 3],
    grounds: &[[u8; 3]],
) -> String {
    // A free level shows the ground of its control, which each look declares for itself.
    let plain = tessera_ui::wcag::readable(Color::Text, text, grounds, false);
    let (fill, ink) = paint.permission(true, text);
    let outline = level_outline(&to_hex(paint.level_outline(grounds)));
    let [plain, fill, ink, secondary] = [plain, fill, ink, secondary].map(to_hex);
    format!(
        "{w} button.permission-level:not(:checked) {{ background-image: none; background-color: transparent; color: {plain}; opacity: 1; }}\n\
{w} button.permission-level:not(:checked) label {{ color: {plain}; opacity: 1; }}\n\
{w} {level}:checked, {w} button.permission-level:checked {{ background-image: none; background-color: {fill}; color: {ink}; opacity: 1; {outline} }}\n\
{w} button.permission-level:checked label {{ color: {ink}; opacity: 1; }}\n\
{w} label.tessera-secondary, {w} label.dim-label {{ color: {secondary}; opacity: 1; }}\n"
    )
}

/// Rules for accent-colored controls and selection.
pub fn control_rules(w: &str, system: &str, paint: AccentPaint, user: bool, dark: bool) -> String {
    let accent = to_hex(paint.control_mark());
    if user {
        let focus = to_hex(tessera_ui::toolkit::focus_ring::color(dark));
        let offset = Ringed::ListRow.outset() - WIDTH;
        format!(
            "{w}:not(.{system}) row.tessera-cycle-row:focus-visible, {w}:not(.{system}) button.tessera-add-row:focus-visible {{ outline: {WIDTH}px solid {focus}; outline-offset: {offset}px; }}\n"
        )
    } else {
        format!(
            "{w} .tessera-area-current:not(.tessera-cycle-row) {{ box-shadow: {RING_OUTLINE} {accent}; }}\n{w} switch:checked {{ background-color: {accent}; background-image: none; border-color: {accent}; }}\n{w} scale > trough > highlight, {w} scale > trough > slider {{ background-color: {accent}; background-image: none; border-color: {accent}; }}\n"
        )
    }
}

#[cfg(test)]
mod tests {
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
        for dark in [false, true] {
            let [window, card, text] = against(dark);
            let paint = AccentPaint::new([53, 132, 228], dark, card);
            let grounds = secondary_grounds(window, card, text, dark);
            let muted = Color::SecondaryText.srgb(dark);
            for (high, wanted) in [(false, 4.5), (true, 7.0)] {
                let ink = paint.secondary(muted, high, &grounds);
                // Window, card, the sidebars of Xfce and of plain GTK, the insets on both.
                for painted in [
                    window,
                    card,
                    window.map(|c| (f64::from(c) * 1.07).round() as u8),
                    composite(text, window, 0.03),
                    composite(text, window, 0.05),
                    composite(text, card, 0.05),
                ] {
                    let ratio = contrast_ratio(ink.map(f64::from), painted.map(f64::from));
                    assert!(
                        ratio >= wanted,
                        "secondary {ink:?} on {painted:?} dark={dark} high={high}: {ratio}"
                    );
                }
            }
        }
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
}
