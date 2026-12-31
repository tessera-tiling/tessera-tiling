// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK translation of the shared preference accent paint.
use super::XfceGreybird;
use super::chrome::RING_OUTLINE;
use tessera_ui::accent::{AccentPaint, to_hex};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::focus_ring::{Ringed, WIDTH};
use tessera_ui::toolkit::names::Color;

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

/// The grounds a permission level stands on: the window, the card and the trays that the GTK looks
/// lay on them, the button face of Xfce and the wash of GNOME.
pub fn level_grounds(window: [u8; 3], card: [u8; 3], text: [u8; 3], dark: bool) -> [[u8; 3]; 5] {
    // shortcut: GTK shades the saturation too, which matters once a theme has a vivid window.
    let shade = |factor: f32| window.map(|c| (f32::from(c) * factor).round().min(255.0) as u8);
    let (top, bottom) = XfceGreybird::SEGMENT_REST_SHADES;
    let wash = DesignValues::adwaita_field_tint(dark);
    [
        window,
        card,
        shade(top),
        shade(bottom),
        tessera_ui::wcag::composite(text, card, wash),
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
            let (_, free) = css
                .split_once("button.permission-level:not(:checked) {")
                .unwrap();
            let (free, _) = free.split_once('}').unwrap();
            assert!(
                free.contains("background-image: none; background-color: transparent;"),
                "the level covers its tray: {free}"
            );
            let (_, ink) = free.split_once("; color: ").unwrap();
            let ink = tessera_ui::accent::parse_hex_rgb(ink.split_once(';').unwrap().0).unwrap();
            for ground in [window, card] {
                let ratio = contrast_ratio(ink.map(f64::from), ground.map(f64::from));
                assert!(ratio >= 4.5, "{ink:?} on {ground:?} dark={dark}: {ratio}");
            }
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
