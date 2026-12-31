// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK translation of the shared preference accent paint.
use super::chrome::RING_OUTLINE;
use tessera_ui::accent::{AccentPaint, to_hex};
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

/// Rules for permission controls and secondary labels.
pub fn preference_rules(
    w: &str,
    level: &str,
    paint: AccentPaint,
    text: [u8; 3],
    muted: [u8; 3],
    high: bool,
    grounds: &[[u8; 3]],
) -> String {
    // A free level shows the ground of its control, which each look declares for itself.
    let plain = tessera_ui::wcag::readable(Color::Text, text, grounds, false);
    let (fill, ink) = paint.permission(true, text);
    let [plain, fill, ink, secondary] =
        [plain, fill, ink, paint.secondary(muted, high, grounds)].map(to_hex);
    format!(
        "{w} button.permission-level:not(:checked) {{ background-image: none; background-color: transparent; color: {plain}; opacity: 1; }}\n\
{w} button.permission-level:not(:checked) label {{ color: {plain}; opacity: 1; }}\n\
{w} {level}:checked, {w} button.permission-level:checked {{ background-image: none; background-color: {fill}; color: {ink}; opacity: 1; }}\n\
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
                false,
                &[window, card],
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
}
