// SPDX-License-Identifier: GPL-3.0-or-later
//! What the daemon loop listens to, and the message each event of the system becomes.

use super::*;
use iced::Subscription;
use tessera_ui::application::ArmedTimer;
use tessera_ui::preferences::chord::{ChordKey, ChordMods, NamedKey};
use tessera_ui::toolkit::event::reorder::{DirectionalOrder, order_arrow};

/// What a painted window reported, for the main thread to hand to its page.
#[derive(Clone, Debug)]
pub(crate) enum PaneEvent {
    Hover(NodeId, bool),
    Control(Msg),
    /// The reader dragged the cycle row `node` and dropped it onto the row `onto`.
    Drop {
        node: NodeId,
        onto: NodeId,
    },
    /// The reader asked with the keys to move what shows the control `node` one place.
    Order {
        node: NodeId,
        arrow: OrderArrow,
    },
    Undo(Option<NodeId>),
    Escape,
    /// A press with Control or Command.
    Chord(RawKeyStroke),
    /// The reader closed the window of this pane key (title bar, window manager).
    Closed(u64),
    /// The system theme is dark.
    Dark(bool),
    /// A pane window changed size, in logical pixels.
    Resized(u64, u32, u32),
}

/// The one timer the windows need until the next turn: a card that goes away, a picture's next
/// frame, a card that fades in, or a card's window the platform could not dress yet.
pub(super) fn due(state: &State, shared: &Shared) -> Option<ArmedTimer> {
    let mut slots = state.slots.values();
    let moves = slots.any(|slot| hud_draw::moves(&slot.view, slot.shown.elapsed()));
    let undressed = !state.dressed && state.may_dress();
    let cards = state.slots.values().filter_map(|slot| slot.deadline);
    let pictures = state.panes.pictures();
    let pictures = pictures.filter_map(|(.., picture)| picture.due());
    shared.due(moves || undressed, cards.chain(pictures))
}

pub(super) fn pane_input(
    event: iced::Event,
    status: iced::event::Status,
    window: window::Id,
) -> Option<Message> {
    use iced::keyboard::{Event, Key, key::Named};
    let by_key = match &event {
        iced::Event::Keyboard(Event::KeyPressed { .. }) => Some(true),
        iced::Event::Mouse(iced::mouse::Event::ButtonPressed(_))
        | iced::Event::Touch(iced::touch::Event::FingerPressed { .. }) => Some(false),
        _ => None,
    };
    if matches!(
        event,
        iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left))
            | iced::Event::Touch(iced::touch::Event::FingerPressed { .. })
    ) {
        // A menu button captures the press and confirms on release.
        return Some(Message::PointerPress(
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
        key: Key::Named(key),
        modifiers,
        ..
    }) = &event
        && status == iced::event::Status::Ignored
        && let Some(arrow) = order_key(*key, *modifiers)
    {
        return Some(Message::Order(window, arrow));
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
    by_key.map(|by_key| Message::FocusInput(window, by_key))
}

pub(super) fn subscription(state: &State, shared: &Shared) -> Subscription<Message> {
    Subscription::batch([
        turns(&shared.waker, due(state, shared)).map(|()| Message::Tick),
        state.panes.redraws(),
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
        iced::event::listen_with(pane_input),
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
                    mods: chord_mods(modifiers),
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

fn chord_mods(held: iced::keyboard::Modifiers) -> ChordMods {
    ChordMods {
        control: held.control(),
        alt: held.alt(),
        shift: held.shift(),
        super_key: held.logo(),
    }
}

/// The move of a row that `key` asks for with the `held` keys, by the rule of the core.
pub(super) fn order_key(
    key: iced::keyboard::key::Named,
    held: iced::keyboard::Modifiers,
) -> Option<OrderArrow> {
    use iced::keyboard::key::Named;
    let key = match key {
        Named::ArrowUp => NamedKey::Up,
        Named::ArrowDown => NamedKey::Down,
        _ => return None,
    };
    order_arrow(key, chord_mods(held), DirectionalOrder::Vertical)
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
