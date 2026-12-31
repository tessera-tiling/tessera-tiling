// SPDX-License-Identifier: GPL-3.0-or-later
//! How a button is painted: the level of a permission, the call to action, a bare text.

use super::*;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::{DrawnValues, IcedButtonPaint};

pub(crate) fn button_style(
    style: &Style,
    theme: &Theme,
    status: button::Status,
    dark: bool,
) -> button::Style {
    let track = style.levels.map(|((track, _, _), on)| (track, on));
    match DrawnValues::iced_button_paint(track, style.fill, style.ink, style.flat) {
        IcedButtonPaint::PermissionTrack(track) => {
            let mut level = button::secondary(theme, status);
            level.background = Some(role(track, dark).into());
            level.text_color = role(Color::Text, dark);
            level
        }
        IcedButtonPaint::Destructive => button::danger(theme, status),
        IcedButtonPaint::Accent if style.levels.is_some() => {
            let mut level = accent_button(theme, status);
            level.border.width = DesignValues::LEVEL_OUTLINE_PX as f32;
            level.border.color = level_edge(theme, crate::platform::prefers_high_contrast());
            level
        }
        IcedButtonPaint::Accent => accent_button(theme, status),
        IcedButtonPaint::OnSelection => {
            let mut pill = button::text(theme, status);
            pill.text_color = role(Color::OnSelection, dark);
            pill
        }
        IcedButtonPaint::Plain => button::text(theme, status),
        IcedButtonPaint::Secondary => button::secondary(theme, status),
    }
}

/// The outline of a chosen permission level; iced's own pair stays with more contrast.
pub(super) fn level_edge(theme: &Theme, high: bool) -> Rgb {
    let palette = theme.extended_palette();
    let bytes = |color: Rgb| {
        let [r, g, b, _] = color.into_rgba8();
        [r, g, b]
    };
    let pair = palette.primary.base;
    let system = high.then(|| (bytes(pair.color), bytes(pair.text)));
    let [r, g, b] = super::look::accent_paint(theme, palette.is_dark).level_edge(system);
    Rgb::from_rgb8(r, g, b)
}

pub(crate) fn accent_button(theme: &Theme, status: button::Status) -> button::Style {
    if crate::platform::prefers_high_contrast() {
        return button::primary(theme, status);
    }
    let ([r, g, b], [red, green, blue]) =
        super::look::accent_paint(theme, theme.extended_palette().is_dark)
            .action(status != button::Status::Disabled);
    let mut style = button::primary(theme, status);
    style.background = Some(Rgb::from_rgb8(r, g, b).into());
    style.text_color = Rgb::from_rgb8(red, green, blue);
    style
}
