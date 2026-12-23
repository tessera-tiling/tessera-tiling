// SPDX-License-Identifier: GPL-3.0-or-later
//! The window of a HUD card.

use iced::{Task, window};

use super::{Message, State};
use crate::hud_draw;

/// Opens or moves the card's window to the rectangle the card fits in.
pub(super) fn place(state: &mut State, id: u64) -> Task<Message> {
    let Some(slot) = state.slots.get(&id) else {
        return Task::none();
    };
    let Some(area) = slot.area else {
        return Task::none();
    };
    let Some(rect) = hud_draw::card_geometry(&slot.view, area) else {
        return Task::none();
    };
    let size = iced::Size::new(rect.width() as f32, rect.height() as f32);
    let origin = iced::Point::new(rect.x() as f32, rect.y() as f32);
    match slot.window {
        Some(window) => Task::batch([
            window::resize(window, size),
            window::move_to(window, origin),
        ]),
        None => {
            let settings = hud_window_settings(origin, size);
            let (window, task) = window::open(settings);
            if let Some(slot) = state.slots.get_mut(&id) {
                slot.window = Some(window);
                state.windows.insert(window, id);
            }
            task.map(|_| Message::Sink)
        }
    }
}

/// The window a HUD card opens: frameless, see-through and above everything,
/// so only the card's own pixels touch the desktop.
pub(super) fn hud_window_settings(origin: iced::Point, size: iced::Size) -> window::Settings {
    window::Settings {
        decorations: false,
        transparent: true,
        level: window::Level::AlwaysOnTop,
        position: window::Position::Specific(origin),
        size,
        #[cfg(target_os = "linux")]
        platform_specific: window::settings::PlatformSpecific {
            // Set at creation: the X11 window manager neither frames, focuses nor stacks it.
            override_redirect: true,
            ..window::settings::PlatformSpecific::default()
        },
        ..window::Settings::default()
    }
}
