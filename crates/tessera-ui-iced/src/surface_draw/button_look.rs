// SPDX-License-Identifier: GPL-3.0-or-later
//! How a button is painted: the level of a permission, the call to action, a bare text.

use super::*;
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
