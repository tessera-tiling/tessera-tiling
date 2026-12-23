// SPDX-License-Identifier: GPL-3.0-or-later
//! The type, the fixed sizes and the theme roles every painted surface shares.

use iced::{Color as Rgb, Theme};
use tessera_ui::toolkit::drawn::{DrawnValues, TagValues};
use tessera_ui::toolkit::names::Color;

/// The system sans-serif family every text of the provider uses. iced's bundled face ships
/// without a bold weight, so a bold heading in it falls back to a monospace face.
#[cfg(target_os = "macos")]
const SYSTEM_SANS: &str = "Helvetica";
#[cfg(windows)]
const SYSTEM_SANS: &str = "Segoe UI";
#[cfg(not(any(target_os = "macos", windows)))]
const SYSTEM_SANS: &str = "DejaVu Sans";
pub(crate) const FONT: iced::Font = iced::Font::with_name(SYSTEM_SANS);

/// The painter's body text size; the measurer shapes at the same size.
pub(crate) const BODY: f32 = 16.0;
pub(crate) const HEADING_ONE: f32 = 28.0;
pub(crate) const HEADING_TWO: f32 = tessera_ui::toolkit::design_values::DesignValues::text(
    tessera_ui::toolkit::names::Text::Subhead,
) as f32;
/// The side of a check box, and the gap between it and its caption.
pub(crate) const CHECK_SIDE: u32 = 16;
pub(crate) const CHECK_GAP: u32 = 9;
/// The circle of a radio button and the gap before its label.
pub(crate) const RADIO_SIDE: u32 = 16;
pub(crate) const RADIO_GAP: u32 = 8;

/// The values of a pill the core draws for `look`, if it is one.
pub(crate) const fn pill(
    look: tessera_ui::toolkit::component::Look,
    drawn: &DrawnValues,
) -> Option<TagValues> {
    use tessera_ui::toolkit::component::Look;
    match look {
        Look::Tag(_) => Some(drawn.areas.tag),
        Look::Here => Some(drawn.areas.here),
        Look::NavBadge(_) => Some(drawn.nav_badge.pill),
        _ => None,
    }
}

/// The text size of a pill: its share of the body text.
pub(crate) fn pill_text(values: TagValues) -> f32 {
    BODY * values.text_percent as f32 / 100.0
}

/// iced's own theme for the light or dark mode, its primary the accent in force when the core
/// holds one.
fn native(dark: bool) -> Theme {
    let stock = if dark { Theme::Dark } else { Theme::Light };
    match tessera_ui::accent::accent_in_force(dark) {
        Some([red, green, blue]) => Theme::custom(
            String::from("Tessera"),
            iced::theme::Palette {
                primary: iced::Color::from_rgb8(red, green, blue),
                ..stock.palette()
            },
        ),
        None => stock,
    }
}

/// The role as the active theme resolves it: a role iced's palette names is that system
/// colour; any other role keeps the value `tessera-ui` declares.
pub(crate) fn role(color: Color, dark: bool) -> Rgb {
    let theme = native(dark);
    let palette = theme.extended_palette();
    match color {
        Color::WindowBackground | Color::Field => palette.background.base.color,
        Color::Text => palette.background.base.text,
        Color::Card | Color::Sidebar | Color::Surface => palette.background.weakest.color,
        Color::Outline | Color::Separator => palette.background.strong.color,
        Color::Hover | Color::Inset => palette.background.weak.color,
        Color::Accent | Color::Focus => palette.primary.base.color,
        Color::OnAccent => palette.primary.base.text,
        Color::Selection => palette.primary.weak.color,
        other => {
            let [red, green, blue] = other.srgb(dark);
            Rgb::from_rgb8(red, green, blue)
        }
    }
}

/// The iced theme of the surface: iced's own light or dark theme.
pub(crate) fn theme(dark: bool) -> Theme {
    native(dark)
}
