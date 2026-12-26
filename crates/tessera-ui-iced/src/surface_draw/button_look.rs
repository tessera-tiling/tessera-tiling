// SPDX-License-Identifier: GPL-3.0-or-later
//! How a button is painted: the level of a permission, the call to action, a bare text.

use super::*;

pub(crate) fn button_style(
    style: &Style,
    theme: &Theme,
    status: button::Status,
    dark: bool,
) -> button::Style {
    if let Some(((track, _, _), on)) = style.levels {
        if on {
            return accent_button(theme, status);
        }
        let mut level = button::secondary(theme, status);
        level.background = Some(role(track, dark).into());
        level.text_color = role(Color::Text, dark);
        return level;
    }
    // A destructive answer also carries the prominent button's OnAccent ink.
    if style.fill == Some(Color::Danger) {
        button::danger(theme, status)
    } else if style.fill == Some(Color::Accent) || style.ink == Some(Color::OnAccent) {
        accent_button(theme, status)
    } else if style.ink == Some(Color::OnSelection) {
        let mut pill = button::text(theme, status);
        pill.text_color = role(Color::OnSelection, dark);
        pill
    } else if style.flat {
        button::text(theme, status)
    } else {
        button::secondary(theme, status)
    }
}

pub(crate) fn accent_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let [r, g, b, _] = palette.primary.base.color.into_rgba8();
    let [cr, cg, cb, _] = palette.background.weakest.color.into_rgba8();
    let ([r, g, b], [red, green, blue]) =
        tessera_ui::accent::AccentPaint::new([r, g, b], palette.is_dark, [cr, cg, cb])
            .action(status != button::Status::Disabled);
    let mut style = button::primary(theme, status);
    style.background = Some(Rgb::from_rgb8(r, g, b).into());
    style.text_color = Rgb::from_rgb8(red, green, blue);
    style
}
