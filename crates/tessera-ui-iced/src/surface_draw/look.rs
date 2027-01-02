// SPDX-License-Identifier: GPL-3.0-or-later
//! The type, the fixed sizes and the theme roles every painted surface shares.

use iced::widget::{button, container};
use iced::{Color as Rgb, Theme};
use tessera_ui::Platform;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::{DrawnValues, IconTileValues, TagValues};
use tessera_ui::toolkit::names::Color;

/// The system sans-serif family every text of the provider uses. iced's bundled face ships
/// without a bold weight, so a bold heading in it falls back to a monospace face.
#[cfg(target_os = "macos")]
const SYSTEM_SANS: &str = DesignValues::iced_sans_face(Platform::MacOs);
#[cfg(windows)]
const SYSTEM_SANS: &str = DesignValues::iced_sans_face(Platform::Windows);
#[cfg(not(any(target_os = "macos", windows)))]
const SYSTEM_SANS: &str = DesignValues::iced_sans_face(Platform::Linux);
pub(crate) const FONT: iced::Font = iced::Font::with_name(SYSTEM_SANS);

/// The painter's body text size; the measurer shapes at the same size.
pub(crate) const BODY: f32 = DesignValues::ICED_BODY_PX;
pub(crate) const HEADING_ONE: f32 = DesignValues::ICED_TITLE_PX;
pub(crate) const HEADING_TWO: f32 =
    DesignValues::text(tessera_ui::toolkit::names::Text::Subhead) as f32;
/// The side of a check box, and the gap between it and its caption.
pub(crate) const CHECK_SIDE: u32 = DesignValues::ICED_CHECK_SIDE;
pub(crate) const CHECK_GAP: u32 = DesignValues::ICED_CHECK_CAPTION_GAP;
/// The circle of a radio button and the gap before its label.
pub(crate) const RADIO_SIDE: u32 = DesignValues::ICED_RADIO_SIDE;
pub(crate) const RADIO_GAP: u32 = DesignValues::ICED_RADIO_CAPTION_GAP;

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
pub(super) fn native(dark: bool, high: bool) -> Theme {
    let stock = if dark { Theme::Dark } else { Theme::Light };
    if high {
        return stock;
    }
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
    role_in_theme(
        color,
        dark,
        &theme(dark),
        crate::platform::prefers_high_contrast,
    )
}

pub(super) fn failure_tag_paint(dark: bool) -> (Rgb, Rgb) {
    use tessera_ui::toolkit::component::TagTone;
    use tessera_ui::toolkit::names::ColorScheme;

    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    let palette = super::icon::Palette;
    let fill = TagTone::FAILURE_FILL.resolve_with(&palette, scheme);
    let ink = TagTone::failure_ink(&palette, scheme);
    (
        Rgb::from_rgba8(
            fill.red,
            fill.green,
            fill.blue,
            f32::from(fill.alpha_percent) / 100.0,
        ),
        Rgb::from_rgb8(ink.red, ink.green, ink.blue),
    )
}

pub(super) fn accent_paint(theme: &Theme, dark: bool) -> tessera_ui::accent::AccentPaint {
    let palette = theme.extended_palette();
    let rgb = |color: Rgb| {
        let [r, g, b, _] = color.into_rgba8();
        [r, g, b]
    };
    let raw = tessera_ui::accent::raw_accent_in_force(dark)
        .unwrap_or_else(|| rgb(palette.primary.base.color));
    let window = rgb(palette.background.base.color);
    let card = rgb(palette.background.weakest.color);
    tessera_ui::accent::AccentPaint::in_preferences(raw, dark, window, card, card)
}

pub(super) fn role_in_theme(color: Color, dark: bool, theme: &Theme, high: fn() -> bool) -> Rgb {
    let palette = theme.extended_palette();
    match color {
        Color::WindowBackground | Color::Field => palette.background.base.color,
        Color::Text => palette.background.base.text,
        Color::Card | Color::Sidebar | Color::Surface => palette.background.weakest.color,
        Color::Outline | Color::Separator => palette.background.strong.color,
        Color::SecondaryText => {
            let [r, g, b] = tessera_ui::wcag::PreferencesPalette::Iced.ink(
                color,
                color.srgb(dark),
                high(),
                |ground| {
                    let [r, g, b, _] = role_in_theme(ground, dark, theme, high).into_rgba8();
                    [r, g, b]
                },
            );
            Rgb::from_rgb8(r, g, b)
        }
        Color::Hover | Color::Inset => palette.background.weak.color,
        Color::Accent => palette.primary.base.color,
        Color::Focus if high() => palette.primary.base.color,
        Color::Focus => {
            let [r, g, b] = accent_paint(theme, dark).control_mark();
            Rgb::from_rgb8(r, g, b)
        }
        Color::Selection if high() => palette.primary.weak.color,
        Color::OnAccent if high() => palette.primary.base.text,
        Color::OnSelection if high() => palette.primary.weak.text,
        Color::OnAccent | Color::OnSelection | Color::Selection => {
            let [r, g, b, _] = palette.primary.weak.color.into_rgba8();
            let [r, g, b] = accent_paint(theme, dark)
                .with_ground([r, g, b])
                .tinted_role(color);
            Rgb::from_rgb8(r, g, b)
        }
        other => {
            let [red, green, blue] = other.srgb(dark);
            Rgb::from_rgb8(red, green, blue)
        }
    }
}

/// The iced theme of the surface: iced's own light or dark theme.
pub(crate) fn theme(dark: bool) -> Theme {
    native(dark, crate::platform::prefers_high_contrast())
}

/// A navigation row: plain text, tinted while its section is open.
pub(super) fn tab_style(
    theme: &Theme,
    status: button::Status,
    open: bool,
    dark: bool,
) -> button::Style {
    let mut style = button::text(theme, status);
    if let Some((fill, ink, border_width)) = DrawnValues::iced_navigation_paint(open) {
        style.background = Some(role(fill, dark).into());
        style.text_color = role(ink, dark);
        style.border = container::bordered_box(theme).border.width(border_width);
    }
    style
}

pub(super) fn tile_style(tile: IconTileValues, dark: bool) -> container::Style {
    let color = |spec: tessera_ui::toolkit::names::ColorSpec| {
        let base = role(spec.role, dark);
        let Some(mix) = spec.mix else {
            return base;
        };
        let other = role(mix.with, dark);
        let blend = |a: f32, b: f32| a + (b - a) * f32::from(mix.percent) / 100.0;
        Rgb::from_rgb(
            blend(base.r, other.r),
            blend(base.g, other.g),
            blend(base.b, other.b),
        )
    };
    container::Style {
        background: Some(color(tile.fill).into()),
        text_color: Some(color(tile.ink)),
        // The fallback renderer keeps the same outline as other grounds in both themes.
        border: iced::Border {
            color: role(Color::Outline, dark),
            width: tile.edge as f32,
            radius: (tile.radius as f32).into(),
        },
        ..Default::default()
    }
}
