// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK translation of the shared preference accent paint.
use super::chrome::{RING_OUTLINE, TINT_INSET, TINT_LINE, TINT_SIDEBAR};
use super::{GnomeHig, XfceGreybird};
use tessera_ui::Design;
use tessera_ui::accent::{AccentPaint, on_accent, to_hex};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::focus_ring::{Ringed, WIDTH};
use tessera_ui::toolkit::names::Color;
use tessera_ui::wcag::{composite, readable};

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

/// Every ground of a secondary label: the window, the card, the sidebar of each GTK look, the
/// current area, whose tint is also that of a card in a group of plain GTK, and an inset.
pub fn secondary_grounds(
    window: [u8; 3],
    card: [u8; 3],
    text: [u8; 3],
    dark: bool,
) -> [[u8; 3]; 7] {
    // An inset lies on the card that is painted: the core's own where the theme names none.
    let inset = if theme_follows(window, dark) {
        Color::Inset.srgb(dark)
    } else {
        composite(text, card, TINT_INSET)
    };
    [
        window,
        card,
        sidebar_ground(window, text, dark),
        shade(window, DesignValues::XFCE_SIDEBAR_SHADE),
        composite(text, window, TINT_LINE),
        inset,
        // libadwaita tints its card from the window.
        composite(
            text,
            composite(text, window, DesignValues::adwaita_field_tint(dark)),
            TINT_INSET,
        ),
    ]
}

/// A level with a mark, and the classes of its banner and of its health card.
const LEVEL_MARKS: [(Level, &str, &str); 3] = [
    (
        Level::Warning,
        "tessera-banner-warning",
        "tessera-level-warning",
    ),
    (
        Level::Success,
        "tessera-banner-success",
        "tessera-level-success",
    ),
    (
        Level::Failure,
        "tessera-drawn-failure",
        "tessera-level-failure",
    ),
];

/// The marks of the levels in a window without libadwaita, in the colours of the core. GTK's own
/// theme names colours for a warning and a success that read 2.8:1 and 2:1 on a light card, and
/// the same red for a failure in both schemes, which reads 2.2:1 on a dark one.
pub fn level_mark_rules(w: &str, dark: bool, band_percent: u8) -> String {
    let card_ground = DrawnValues::plain_gtk_card_role(dark).srgb(dark);
    let tint = f64::from(band_percent) / 100.0;
    let mark = |card: &str, role: Color| {
        let color = to_hex(role.srgb(dark));
        format!(
            "\
{w} .tessera-health-card.{card} image, \
{w} .tessera-health-card.{card} drawingarea {{ color: {color}; }}
"
        )
    };
    let icon = |banner: &str, role: Color, show_band: bool| {
        let color = role.srgb(dark);
        // A mark needs 3:1, as the focus ring does.
        let ink = if show_band {
            let band = composite(color, card_ground, tint);
            readable(Color::Focus, color, &[band], false)
        } else {
            color
        };
        let ink = to_hex(ink);
        format!("{w} .{banner} .tessera-notice-icon {{ color: {ink}; }}\n")
    };
    let band = |banner: &str, role: Color| {
        let [card_ground, color] = [card_ground, role.srgb(dark)].map(to_hex);
        format!(
            "{w} .tessera-banner.{banner}:not(.tessera-status-line) \
             {{ background-color: mix({card_ground}, {color}, {tint}); }}\n"
        )
    };
    let mut css = String::new();
    for (level, banner, card) in LEVEL_MARKS {
        if let Some((role, show_band)) = DrawnValues::gtk_plain_mark(level, dark) {
            if show_band {
                css += &band(banner, role);
            }
            css += &icon(banner, role, show_band);
            css += &mark(card, role);
        }
    }
    css += &format!(
        "{w} .tessera-banner .tessera-notice-icon, {w} .tessera-health-card.tessera-level-warning image {{ -gtk-icon-palette: error currentColor, warning currentColor, success currentColor; }}\n{w} .tessera-health-card.tessera-level-warning {{ background-color: {card}; }}\n",
        card = GnomeHig.color(DrawnValues::plain_gtk_card_role(dark)),
    );
    let danger = to_hex(Color::Danger.srgb(dark));
    let ink = to_hex(Color::Text.srgb(dark));
    css += &format!(
        "{w} .tessera-banner.tessera-banner-warning label, {w} .tessera-banner.tessera-drawn-failure label {{ color: {ink}; }}\n"
    );
    css += &format!(
        "{w} .tessera-banner.tessera-banner-warning button label, {w} .tessera-banner.tessera-drawn-failure button label {{ color: inherit; }}\n"
    );
    // The text of a refusal and of a shortcut conflict. It also stands on the window itself, and
    // on the grey of Greybird the red alone reads 4.2:1: a fifth of the text colour takes it past
    // 4.5:1 in both schemes.
    css += &format!(
        "{w} label.error {{ color: @theme_fg_color; }}\n{w} image.error {{ color: mix({danger}, @theme_fg_color, {}); }}\n",
        DrawnValues::GTK_ERROR_LABEL_INK_SHARE,
    );
    // The theme lays a red veil under the text of a refused field, which takes more of that colour.
    css + &format!(
        "{w} entry.error, {w} spinbutton.error \
         {{ color: mix({danger}, @theme_fg_color, {}); }}\n",
        DrawnValues::GTK_REJECTED_FIELD_INK_SHARE,
    )
}

/// The marks that stand on a surface of the theme. For a theme that follows the scheme this is the
/// line of a success, which has no box and stands on the window. The band of [`DrawnValues::gtk_plain_mark`] is a surface of the scheme and keeps its mark.
pub fn theme_mark_rules(
    w: &str,
    window: [u8; 3],
    card: [u8; 3],
    text: [u8; 3],
    dark: bool,
) -> String {
    let grounds = secondary_grounds(window, card, text, dark);
    let refused = composite(
        text,
        Color::Danger.srgb(dark),
        DrawnValues::GTK_ERROR_LABEL_INK_SHARE,
    );
    let refused = to_hex(readable(Color::Focus, refused, &grounds, false));
    let error = format!(
        "{w} image.error, {w} .tessera-health-card image.error {{ color: {refused}; -gtk-icon-palette: error currentColor, warning currentColor, success currentColor; }}\n"
    );
    if theme_follows(window, dark) {
        let role = Color::Success;
        let ink = to_hex(readable(role, role.srgb(dark), &[window], false));
        return error
            + &format!(
                "{w} .tessera-banner-success.tessera-status-line .tessera-notice-icon {{ color: {ink}; }}\n"
            );
    }
    let ink = |role: Color| to_hex(readable(role, role.srgb(dark), &grounds, false));
    let accent = ink(Color::Accent);
    let mut css = error
        + &format!(
            "{w} .tessera-banner-info .tessera-notice-icon, {w} flowboxchild.layout-card:selected label.tessera-seal {{ color: {accent}; }}\n"
        );
    for (level, banner, health) in LEVEL_MARKS {
        let Some((role, scheme_band)) = DrawnValues::gtk_plain_mark(level, dark) else {
            continue;
        };
        let ink = ink(role);
        css += &format!(
            "{w} .tessera-health-card.{health} image, {w} .tessera-health-card.{health} drawingarea {{ color: {ink}; }}\n"
        );
        if !scheme_band {
            css += &format!(
                "{w} .tessera-banner.{banner} label {{ color: @theme_fg_color; }}\n{w} .tessera-banner.{banner} .tessera-notice-icon {{ color: {ink}; }}\n"
            );
        }
    }
    css
}

/// Text and lines with more contrast, independent of the accent providers. Fills keep the theme's
/// colours. A banner with a band keeps its own pair instead of inheriting the window's ink.
pub fn contrast_rules(
    w: &str,
    window: [u8; 3],
    card: [u8; 3],
    text: [u8; 3],
    dark: bool,
) -> String {
    let grounds = secondary_grounds(window, card, text, dark);
    let ink = to_hex(readable(Color::SecondaryText, text, &grounds, true));
    let line = to_hex(readable(Color::Outline, text, &grounds, true));
    let mut css = format!(
        "{w}, {w} label, {w} label.error {{ color: {ink}; }}\n\
{w} label.tessera-secondary, {w} label.dim-label, {w} .tessera-group-title {{ color: {ink}; opacity: 1; }}\n\
{w} button label {{ color: inherit; }}\n\
{w} .tessera-drawn-card, {w} frame.tessera-group-frame, {w} .tessera-row {{ border-color: {line}; }}\n"
    );
    let base = if theme_follows(window, dark) {
        Color::Card.srgb(dark)
    } else {
        card
    };
    for (scope, drawn) in [
        (String::new(), DrawnValues::DEFAULT),
        (
            ".tessera-xfce".to_owned(),
            DrawnValues::for_design(Design::Xfce),
        ),
    ] {
        let w = format!("{w}:not(.tessera-adw){scope}");
        let tint = f64::from(drawn.notice_fill_percent) / 100.0;
        for (level, banner, _) in LEVEL_MARKS {
            let (role, scheme_band) = DrawnValues::gtk_plain_mark(level, dark).unwrap();
            let ground = if scheme_band {
                DrawnValues::plain_gtk_card_role(dark).srgb(dark)
            } else {
                base
            };
            let tint = if level == Level::Success { 0.0 } else { tint };
            let band = composite(role.srgb(dark), ground, tint);
            let ink = to_hex(readable(Color::SecondaryText, text, &[band], true));
            css += &format!(
                "{w} .tessera-banner.{banner}:not(.tessera-status-line) label {{ color: {ink}; opacity: 1; }}\n"
            );
        }
        let band = composite(Color::Accent.srgb(dark), base, tint);
        let ink = to_hex(readable(Color::SecondaryText, text, &[band], true));
        css += &format!(
            "{w} .tessera-banner.tessera-banner-info:not(.tessera-status-line) label {{ color: {ink}; opacity: 1; }}\n"
        );
    }
    css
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
    let plain = readable(Color::Text, text, grounds, false);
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
mod sweep;
#[cfg(test)]
mod tests;
