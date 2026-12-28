// SPDX-License-Identifier: GPL-3.0-or-later
//! What the daemon loop listens to, and the message each event of the system becomes.

use super::*;
use iced::{Subscription, time};
use tessera_ui::preferences::chord::{ChordKey, ChordMods};

pub(super) fn subscription() -> Subscription<Message> {
    Subscription::batch([
        time::every(TICK).map(Message::Tick),
        window::open_events().map(Message::Opened),
        window::close_events().map(Message::Closed),
        window::resize_events().map(|(id, size)| Message::Resized(id, size)),
        window::events().filter_map(|(id, event)| match event {
            window::Event::Rescaled(scale) => Some(Message::Rescaled(id, scale)),
            window::Event::Focused => Some(Message::Focused(id)),
            window::Event::Unfocused => Some(Message::Blur(id)),
            window::Event::Moved(origin) => Some(Message::Moved(id, origin)),
            _ => None,
        }),
        iced::system::theme_changes().filter_map(theme_change),
        iced::event::listen_with(drag::pointer),
        iced::event::listen_with(|event, status, window| {
            use iced::keyboard::{Event, Key, key::Named};
            if matches!(
                event,
                iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left))
                    | iced::Event::Touch(iced::touch::Event::FingerPressed { .. })
            ) {
                // A menu button captures the press and confirms on release.
                return Some(Message::CheckEntry(
                    window,
                    status == iced::event::Status::Ignored,
                ));
            }
            if matches!(
                event,
                iced::Event::Keyboard(Event::KeyPressed {
                    key: Key::Named(Named::Escape),
                    ..
                })
            ) {
                return Some(Message::CheckEntry(window, false));
            }
            if let iced::Event::Keyboard(Event::KeyPressed {
                key:
                    Key::Named(
                        key @ (Named::Enter
                        | Named::Space
                        | Named::Tab
                        | Named::ArrowUp
                        | Named::ArrowDown
                        | Named::ArrowLeft
                        | Named::ArrowRight),
                    ),
                modifiers,
                repeat: false,
                ..
            }) = event
                && status == iced::event::Status::Ignored
                && !modifiers.control()
                && !modifiers.logo()
                && !modifiers.alt()
            {
                return Some(Message::PaneKey(window, key, modifiers.shift()));
            }
            None
        }),
        iced::keyboard::listen().filter_map(|event| match event {
            iced::keyboard::Event::ModifiersChanged(m) => Some(Message::Held(m)),
            iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Character(c),
                modifiers,
                ..
            } if c.eq_ignore_ascii_case("z") && modifiers == iced::keyboard::Modifiers::COMMAND => {
                Some(Message::CheckUndo)
            }
            iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                ..
            } => Some(Message::Escape),
            iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Character(c),
                modifiers,
                ..
            } if modifiers.control() || modifiers.logo() => c.chars().next().map(|c| {
                Message::Chord(RawKeyStroke {
                    key: ChordKey::Char(c.to_ascii_lowercase()),
                    mods: ChordMods {
                        control: modifiers.control(),
                        alt: modifiers.alt(),
                        shift: modifiers.shift(),
                        super_key: modifiers.logo(),
                    },
                    pressed: true,
                })
            }),
            iced::keyboard::Event::KeyPressed { key, .. } => {
                guide::GuideKey::of(&key).map(Message::GuideKey)
            }
            _ => None,
        }),
    ])
}

/// The scheme a system theme change sets. A change without a preference sets none: an X11
/// window reports one on opening, which would otherwise drop the dark the portal gave.
pub(super) fn theme_change(mode: iced::theme::Mode) -> Option<Message> {
    match mode {
        iced::theme::Mode::Dark => Some(Message::Dark(true)),
        iced::theme::Mode::Light => Some(Message::Dark(false)),
        iced::theme::Mode::None => None,
    }
}

// Check every entry, including empty search fields that ignored the key.
pub(super) fn undo_target(focus: &[bool]) -> Message {
    if tessera_ui::toolkit::event::routing::undo_from_entries(focus) {
        Message::Undo
    } else {
        Message::Sink
    }
}
