// SPDX-License-Identifier: GPL-3.0-or-later
//! The window of a HUD card.

use std::time::Instant;

use iced::{Element, Task, window};
use tessera_core::geometry::Rect;

use super::{HudCommand, HudView, Message, State, guide};
use crate::{hud_draw, platform};

/// One HUD card on screen.
pub(super) struct Slot {
    pub(super) view: HudView,
    pub(super) area: Option<Rect>,
    pub(super) window: Option<window::Id>,
    /// The window of the badge, where it has one of its own.
    pub(super) badge: Option<window::Id>,
    /// The accessibility adapter is attached, so the window may show.
    pub(super) attached: bool,
    pub(super) shown: Instant,
    pub(super) deadline: Option<Instant>,
    pub(super) scale: f32,
    pub(super) dark: bool,
}

impl Slot {
    pub(super) fn regenerate(&self) {
        if let (Some(area), Some(comparison)) = (self.area, &self.view.comparison) {
            comparison.request(&self.view.card, area, self.scale);
        }
    }
}

impl State {
    /// What `window` shows when it is the one of a badge.
    pub(super) fn badge_view(&self, window: window::Id) -> Option<Element<'static, Message>> {
        if let Some(g) = self.guide.as_ref().filter(|g| g.badge == Some(window)) {
            return Some(guide::badge_view(g));
        }
        let mut slots = self.slots.values();
        let slot = slots.find(|slot| slot.badge == Some(window))?;
        let view = &slot.view;
        let alpha = hud_draw::card_alpha(view, slot.shown.elapsed());
        let room = hud_draw::room(&view.card);
        Some(hud_draw::around(
            view.card,
            room,
            view.direction,
            true,
            alpha,
        ))
    }

    /// Whether the HUD window may be dressed: the platform finds it by its title, so every card
    /// that has a window must be ready to show.
    pub(super) fn may_dress(&self) -> bool {
        !self.windows.is_empty()
            && self
                .slots
                .values()
                .all(|slot| slot.window.is_none() || slot.attached)
    }
}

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
                badge: None,
                attached: false,
                shown: now,
                deadline: None,
                scale: 1.0,
                dark: true,
            });
            slot.view = *view;
            slot.shown = now;
            slot.regenerate();
            Some(place(state, id))
        }
        HudCommand::Destroy(id) => {
            let slot = state.slots.remove(&id)?;
            let window = slot.window?;
            crate::a11y::adapter::detach(window);
            state.windows.remove(&window);
            Some(close(window, slot.badge))
        }
        HudCommand::SetTimeout(id, timeout) => {
            let slot = state.slots.get_mut(&id)?;
            slot.deadline = Instant::now().checked_add(timeout);
            None
        }
        HudCommand::PlaceWithin(id, area) => {
            let slot = state.slots.get_mut(&id)?;
            if slot.area != Some(area) {
                slot.area = Some(area);
                slot.regenerate();
            }
            Some(place(state, id))
        }
    }
}

/// Closes the window of a card or of the guide, its badge first.
pub(super) fn close(window: window::Id, badge: Option<window::Id>) -> Task<Message> {
    Task::batch(badge.into_iter().chain([window]).map(window::close))
}

/// Opens the hidden window of a badge where it has one of its own and the card a clear `room`.
pub(super) fn open_badge(room: iced::Padding) -> (Option<window::Id>, Task<Message>) {
    if !platform::OWN_BADGE || room == iced::Padding::ZERO {
        return (None, Task::none());
    }
    // `hold` gives it its place and size.
    let size = iced::Size::new(1.0, 1.0).expand(room);
    let (id, task) = window::open(hud_window_settings(iced::Point::ORIGIN, size));
    (Some(id), task.discard())
}

/// The card's rectangle in its own window, inside the clear room.
pub(super) fn own_rect(slot: &Slot) -> Option<Rect> {
    let card = hud_draw::card_geometry(&slot.view, slot.area?)?;
    let room = hud_draw::own_room(hud_draw::room(&slot.view.card));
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
    let room = hud_draw::own_room(hud_draw::room(&slot.view.card));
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
            let (badge, badge_opens) = open_badge(hud_draw::room(&slot.view.card));
            let settings = hud_window_settings(origin, size);
            let (window, task) = window::open(settings);
            if let Some(slot) = state.slots.get_mut(&id) {
                slot.window = Some(window);
                slot.badge = badge;
                state.windows.insert(window, id);
            }
            Task::batch([badge_opens, task.map(|_| Message::Sink)])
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

/// Gives `window` the shape of its card: a click beside the card reaches the window below.
#[cfg(target_os = "linux")]
pub(super) fn shape(state: &State, window: window::Id) -> Task<Message> {
    let cards = state.slots.values();
    let cards = cards.filter(|slot| slot.attached && slot.view.press.enabled());
    let cards =
        cards.filter_map(|slot| Some((slot.window?, hud_draw::room(&slot.view.card), None)));
    let guide = state.guide.iter().map(|g| {
        (
            g.id,
            guide::room(&g.look),
            g.shaped.then_some((g.look, g.direction)),
        )
    });
    let Some((id, room, badge)) = cards.chain(guide).find(|(id, ..)| *id == window) else {
        return Task::none();
    };
    window::scale_factor(id).then(move |scale| {
        window::run(id, move |handle| {
            platform::pass_room(handle, room, scale, badge)
        })
        .discard()
    })
}

/// Gives `window` the shape of its card: a click beside the card reaches the window below.
#[cfg(target_os = "windows")]
pub(super) fn shape(state: &State, window: window::Id) -> Task<Message> {
    let mut cards = state.slots.values();
    let card = cards.find(|slot| slot.window == Some(window));
    let card = card.map(|slot| slot.view.card.radius);
    let guide = state.guide.as_ref().filter(|g| g.id == window);
    let ground = guide.and_then(|g| g.canvas.cells.first());
    let Some(radius) = card.or(ground.map(|cell| cell.radius as u32)) else {
        return Task::none();
    };
    window::scale_factor(window).then(move |scale| {
        window::run(window, move |handle| {
            platform::round_window(handle, radius, scale)
        })
        .discard()
    })
}

/// Shows the badge of `window`, a card or the guide, over it, in a window that takes no click.
#[cfg(target_os = "macos")]
pub(super) fn shape(state: &State, window: window::Id) -> Task<Message> {
    let cards = state.slots.values().filter(|slot| slot.attached);
    let cards =
        cards.filter_map(|slot| Some((slot.window?, slot.badge?, hud_draw::room(&slot.view.card))));
    let guide = state.guide.iter();
    let guide = guide.filter_map(|g| Some((g.id, g.badge?, super::guide::room(&g.look))));
    let Some((_, badge, room)) = cards.chain(guide).find(|(id, ..)| *id == window) else {
        return Task::none();
    };
    window::run(window, |handle| platform::window_number(handle)).then(move |number| {
        window::run(badge, move |handle| {
            platform::hold_badge(handle, number, room)
        })
        .discard()
    })
}
