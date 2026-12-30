// SPDX-License-Identifier: GPL-3.0-or-later
//! Styles of the iced HUD card and its buttons.

use super::{HUD_BUTTON, HudCard, button, color, color_hud, container};

pub(super) fn button_style(card: &HudCard, status: button::Status, alpha: f32) -> button::Style {
    let fill = match status {
        button::Status::Hovered | button::Status::Pressed => HUD_BUTTON.hover,
        button::Status::Active | button::Status::Disabled => HUD_BUTTON.fill,
    };
    button::Style {
        background: Some(iced::Background::Color(color(fill, alpha))),
        text_color: color(HUD_BUTTON.text, alpha),
        border: iced::Border {
            color: color(card.text, alpha),
            width: card.border_width as f32,
            radius: iced::border::Radius::new(HUD_BUTTON.radius as f32),
        },
        ..button::Style::default()
    }
}

pub(super) fn card_style(card: &HudCard, alpha: f32) -> container::Style {
    container::Style {
        background: Some(iced::Background::Color(color(card.background, alpha))),
        text_color: Some(color(card.text, alpha)),
        border: iced::border::Border {
            color: color(card.text, alpha),
            width: card.border_width as f32,
            radius: iced::border::Radius::new(card.radius as f32),
        },
        shadow: iced::Shadow {
            color: color_hud(card.shadow, alpha),
            offset: iced::Vector::new(0.0, card.shadow_offset_y as f32),
            blur_radius: card.shadow_blur as f32,
        },
        snap: false,
    }
}
