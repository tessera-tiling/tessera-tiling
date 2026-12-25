// SPDX-License-Identifier: GPL-3.0-or-later
//! The window of a HUD card.

use std::time::Instant;

use iced::{Task, window};
use tessera_core::geometry::Rect;

use super::{HudCommand, Message, Slot, State, guide};
use crate::{hud_draw, platform};

/// Carries out one duty of the HUD.
pub(super) fn apply(state: &mut State, command: HudCommand) -> Option<Task<Message>> {
    match command {
        HudCommand::Show(id, view) => {
            state.dressed = false;
            let now = Instant::now();
            let slot = state.slots.entry(id).or_insert(Slot {
                view: (*view).clone(),
                area: None,
                window: None,
                attached: false,
                shown: now,
                deadline: None,
            });
            slot.view = *view;
            slot.shown = now;
            Some(place(state, id))
        }
        HudCommand::Destroy(id) => {
            let slot = state.slots.remove(&id)?;
            let window = slot.window?;
            crate::a11y::adapter::detach(window);
            state.windows.remove(&window);
            Some(window::close(window))
        }
        HudCommand::SetTimeout(id, timeout) => {
            let slot = state.slots.get_mut(&id)?;
            slot.deadline = Instant::now().checked_add(timeout);
            None
        }
        HudCommand::PlaceWithin(id, area) => {
            let slot = state.slots.get_mut(&id)?;
            slot.area = Some(area);
            Some(place(state, id))
        }
    }
}

/// The card's rectangle in its own window, inside the clear room.
pub(super) fn own_rect(slot: &Slot) -> Option<Rect> {
    let card = hud_draw::card_geometry(&slot.view, slot.area?)?;
    let room = hud_draw::room(&slot.view.card);
    Rect::new(
        room.left as i32,
        room.top as i32,
        card.width(),
        card.height(),
    )
}

/// Where the card's window stands and how large it is: the card keeps its place on the screen, and
/// the clear room lies outside it.
pub(super) fn frame(slot: &Slot) -> Option<(iced::Point, iced::Size)> {
    let card = hud_draw::card_geometry(&slot.view, slot.area?)?;
    let room = hud_draw::room(&slot.view.card);
    let origin = iced::Point::new(card.x() as f32 - room.left, card.y() as f32 - room.top);
    let size = iced::Size::new(card.width() as f32, card.height() as f32);
    Some((origin, size.expand(room)))
}

/// Opens or moves the card's window to the rectangle the card fits in.
pub(super) fn place(state: &mut State, id: u64) -> Task<Message> {
    let Some(slot) = state.slots.get(&id) else {
        return Task::none();
    };
    if slot.area.is_none() {
        return Task::none();
    }
    if let Some(window) = slot.window {
        crate::a11y::adapter::update_card(window, slot.view.accessibility(own_rect(slot)));
    }
    let Some((origin, size)) = frame(slot) else {
        return Task::none();
    };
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

/// Dresses the card, which shows it on macOS and Windows. A card whose accessibility adapter is
/// not attached yet stays hidden: a later call dresses it.
pub(super) fn dress(state: &mut State) {
    state.dressed = state.may_dress()
        && platform::dress_hud_window(state.slots.values().any(|slot| slot.view.press.enabled()));
}

/// Shows the card of `window`, whose accessibility adapter is attached now, without activation.
pub(super) fn show_attached(state: &mut State, window: window::Id) -> Task<Message> {
    let Some(slot) = state
        .windows
        .get(&window)
        .and_then(|id| state.slots.get_mut(id))
    else {
        return Task::none();
    };
    slot.attached = true;
    dress(state);
    // The dress of an X11 window sets its input shape only. Such a window takes no focus.
    if cfg!(target_os = "linux") {
        window::set_mode(window, window::Mode::Windowed)
    } else {
        Task::none()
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
        // Until the accessibility adapter is attached, as for a pane window.
        visible: false,
        #[cfg(target_os = "linux")]
        platform_specific: window::settings::PlatformSpecific {
            // Set at creation: the X11 window manager neither frames, focuses nor stacks it.
            override_redirect: true,
            ..window::settings::PlatformSpecific::default()
        },
        ..window::Settings::default()
    }
}

/// Lets a click in the clear room around `only`, or around every window that takes a press, reach
/// the window below.
pub(super) fn pass_room(state: &State, only: Option<window::Id>) -> Task<Message> {
    let cards = state
        .slots
        .values()
        .filter(|slot| slot.attached && slot.view.press.enabled())
        .filter_map(|slot| Some((slot.window?, hud_draw::room(&slot.view.card))));
    let guide = state.guide.iter().map(|g| (g.id, guide::room(&g.look)));
    Task::batch(
        cards
            .chain(guide)
            .filter(|(id, _)| only.is_none_or(|only| only == *id))
            .map(|(id, room)| {
                window::scale_factor(id).then(move |scale| {
                    window::run(id, move |handle| platform::pass_room(handle, room, scale))
                        .discard()
                })
            }),
    )
}
