// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK translation of the shared preference accent paint.
use super::chrome::RING_OUTLINE;
use tessera_ui::accent::{AccentPaint, to_hex};
use tessera_ui::toolkit::focus_ring::{Ringed, WIDTH};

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
    let (track, plain) = paint.permission(false, text);
    let (fill, ink) = paint.permission(true, text);
    let [track, plain, fill, ink, secondary] = [
        track,
        plain,
        fill,
        ink,
        paint.secondary(muted, high, grounds),
    ]
    .map(to_hex);
    format!(
        "{w} button.permission-level:not(:checked) {{ background-image: none; background-color: {track}; color: {plain}; opacity: 1; }}\n\
{w} button.permission-level:not(:checked) label {{ color: {plain}; opacity: 1; }}\n\
{w} {level}:checked, {w} button.permission-level:checked {{ background-image: none; background-color: {fill}; color: {ink}; opacity: 1; }}\n\
{w} button.permission-level:checked label {{ color: {ink}; opacity: 1; }}\n\
{w} label.tessera-secondary, {w} label.dim-label {{ color: {secondary}; opacity: 1; }}\n"
    )
}

/// Rules for accent-colored controls and selection.
pub fn control_rules(w: &str, system: &str, paint: AccentPaint, user: bool, dark: bool) -> String {
    let accent = to_hex(paint.control_mark());
    let focus = to_hex(paint.text());
    let on = to_hex(paint.symbol());
    let offset = Ringed::ListRow.outset() - WIDTH;
    let native_focus = to_hex(tessera_ui::toolkit::focus_ring::color(dark));
    if user {
        format!(
            "{w}:not(.{system}) row.tessera-cycle-row:focus-visible, {w}:not(.{system}) button.tessera-add-row:focus-visible {{ outline: {WIDTH}px solid {focus}; outline-offset: {offset}px; }}\n\
{w}.{system} row.tessera-cycle-row:focus-visible, {w}.{system} button.tessera-add-row:focus-visible {{ outline: {WIDTH}px solid {native_focus}; outline-offset: {offset}px; }}\n\
{w} .tessera-area-current:not(.tessera-cycle-row) {{ box-shadow: {RING_OUTLINE} {accent}; }}\n\
{w} switch:checked {{ background-color: {accent}; background-image: none; border-color: {accent}; }}\n\
{w} switch:checked > slider {{ background-color: {on}; background-image: none; }}\n\
{w} scale > trough > highlight, {w} scale > trough > slider {{ background-color: {accent}; background-image: none; border-color: {accent}; }}\n"
        )
    } else {
        format!(
            "{w} .tessera-area-current:not(.tessera-cycle-row) {{ box-shadow: {RING_OUTLINE} {accent}; }}\n\
{w} switch:checked {{ background-color: {accent}; }}\n\
{w} scale > trough > highlight, {w} scale > trough > slider {{ background-color: {accent}; border-color: {accent}; }}\n"
        )
    }
}
