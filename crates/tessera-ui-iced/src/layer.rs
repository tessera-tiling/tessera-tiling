// SPDX-License-Identifier: GPL-3.0-or-later
//! The layer-shell host of the HUD card on wlr-layer-shell compositors (placement `Surface`).
//!
//! A second engine next to [`crate::shell`]: `iced_layershell`'s daemon is not `iced::daemon`,
//! and a layer surface places itself by anchor and size, never by an absolute origin. The
//! card therefore lives inside one output-sized, click-through overlay that never asks for
//! the keyboard, and sits at the spot the core fits it (`hud_draw::card_geometry` on the
//! overlay's own size), so the geometry stays the core's. The timers, the wakes and the
//! command queue are the shell's [`Shared`].
// The `to_layer_message` macro also writes popup/menu helpers this host does not call.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::widget::{responsive, text};
use iced::{Color, Element, Subscription, Task, window};
use iced_layershell::build_pattern::daemon;
use iced_layershell::reexport::{
    Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption,
};
use iced_layershell::settings::{LayerShellSettings, Settings, StartMode};
use iced_layershell::to_layer_message;

use tessera_core::geometry::Rect;

use crate::hud_draw;
use crate::shell::{HudCommand, HudView, Queued, Shared, turns};

/// The layer-shell namespace compositors list the overlay under.
const NAMESPACE: &str = "tessera-hud";

#[to_layer_message(multi)]
#[derive(Clone, Debug)]
enum Message {
    Press(window::Id, tessera_ui::hud::HudPress, usize),
    Sized(window::Id, iced::Size),
    Held(iced::keyboard::Modifiers),
    GuideKey(crate::shell::guide::GuideKey),
    ChangeKeys,
    Escape,
    Blur(window::Id),
    Tick,
    Rescaled(window::Id, f32),
    Dark(bool),
}

/// One HUD card on screen.
struct Slot {
    size: Option<iced::Size>,
    view: HudView,
    window: window::Id,
    shown: Instant,
    deadline: Option<Instant>,
    scale: f32,
    dark: bool,
}

impl Slot {
    fn regenerate(&self) {
        if let (Some(size), Some(comparison)) = (self.size, &self.view.comparison)
            && let Some(area) = Rect::new(0, 0, size.width as u32, size.height as u32)
        {
            comparison.request(&self.view.card, area, self.scale);
        }
    }
}

#[derive(Default)]
struct State {
    guide: Option<crate::shell::guide::GuideWindow>,
    slots: HashMap<u64, Slot>,
    windows: HashMap<window::Id, u64>,
}

/// Runs the layer-shell daemon until [`Shared::request_quit`], then returns `0`.
pub(crate) fn run(shared: Arc<Shared>) -> u8 {
    let update_shared = Arc::clone(&shared);
    let result = daemon(
        State::default,
        NAMESPACE,
        move |state: &mut State, message: Message| update(state, message, &update_shared),
        view,
    )
    .subscription(move |state: &State| -> Subscription<Message> {
        Subscription::batch([
            turns(&shared.waker, due(state, &shared)).map(|()| Message::Tick),
            window::resize_events().map(|(id, size)| Message::Sized(id, size)),
            iced::keyboard::listen().filter_map(|event| match event {
                iced::keyboard::Event::ModifiersChanged(m) => Some(Message::Held(m)),
                iced::keyboard::Event::KeyPressed {
                    key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                    ..
                } => Some(Message::Escape),
                iced::keyboard::Event::KeyPressed { key, .. } => {
                    crate::shell::guide::GuideKey::of(&key).map(Message::GuideKey)
                }
                _ => None,
            }),
            window::events().filter_map(|(id, event)| match event {
                window::Event::Opened { size, .. } => Some(Message::Sized(id, size)),
                window::Event::Unfocused => Some(Message::Blur(id)),
                window::Event::Rescaled(scale) => Some(Message::Rescaled(id, scale)),
                _ => None,
            }),
            iced::system::theme_changes().filter_map(|theme| match theme {
                iced::theme::Mode::Dark => Some(Message::Dark(true)),
                iced::theme::Mode::Light => Some(Message::Dark(false)),
                iced::theme::Mode::None => None,
            }),
        ])
    })
    .style(|_state: &State, _theme: &iced::Theme| iced::theme::Style {
        background_color: Color::TRANSPARENT,
        text_color: Color::WHITE,
    })
    .settings(Settings {
        layer_settings: LayerShellSettings {
            // No surface until the first card: a daemon with nothing to show maps nothing.
            start_mode: StartMode::Background,
            ..LayerShellSettings::default()
        },
        default_font: crate::surface_draw::FONT,
        ..Settings::default()
    })
    .run();
    u8::from(result.is_err())
}

/// The one timer the cards need until the next turn: one goes away, or one fades in.
fn due(state: &State, shared: &Shared) -> Option<tessera_ui::application::ArmedTimer> {
    let mut slots = state.slots.values();
    let moves = slots.any(|slot| hud_draw::moves(&slot.view, slot.shown.elapsed()));
    shared.due(moves, state.slots.values().filter_map(|slot| slot.deadline))
}

/// The overlay a card opens: the whole focused output, above everything, click-through and
/// never asking for the keyboard, so the focused window keeps both focus and clicks.
fn overlay_settings() -> NewLayerShellSettings {
    NewLayerShellSettings {
        size: Some((0, 0)),
        layer: Layer::Overlay,
        anchor: Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right,
        exclusive_zone: Some(-1),
        margin: None,
        keyboard_interactivity: KeyboardInteractivity::None,
        output_option: OutputOption::Active,
        events_transparent: true,
        namespace: Some(NAMESPACE.to_string()),
    }
}

fn update(state: &mut State, message: Message, shared: &Arc<Shared>) -> Task<Message> {
    if let Message::Press(window, press, index) = message {
        if let Some(id) = state.windows.get(&window).copied()
            && press.activate_button(index)
        {
            return apply(state, HudCommand::Destroy(id)).unwrap_or_else(Task::none);
        }
        return Task::none();
    }
    if let Message::Sized(window, size) = message
        && let Some(slot) = state
            .windows
            .get(&window)
            .and_then(|id| state.slots.get_mut(id))
    {
        if slot.size != Some(size) {
            slot.size = Some(size);
            slot.regenerate();
        }
        crate::a11y::adapter::update_card(window, slot.view.accessibility(pointer_rect(slot)));
        return input_region(slot);
    }
    if let Message::Rescaled(window, scale) = message {
        if let Some(slot) = state
            .windows
            .get(&window)
            .and_then(|id| state.slots.get_mut(id))
            && slot.scale != scale
        {
            slot.scale = scale;
            slot.regenerate();
        }
        return Task::none();
    }
    if let Message::Dark(dark) = message {
        for slot in state.slots.values_mut() {
            if slot.dark != dark {
                slot.dark = dark;
                slot.regenerate();
            }
        }
        return Task::none();
    }
    if let Message::Sized(window, size) = message
        && let Some(g) = state.guide.as_ref().filter(|g| g.id == window)
    {
        let room = crate::shell::guide::room(&g.look);
        return region(
            window,
            Rect::new(
                0,
                room.top as i32,
                size.width as u32,
                (size.height - room.y()) as u32,
            ),
        );
    }
    if let Message::Held(m) = message
        && state.guide.is_some()
    {
        let held = tessera_ui::panel::Held {
            ctrl: m.control(),
            alt: m.alt(),
            shift: m.shift(),
            meta: m.logo(),
        };
        shared.guide_reports(tessera_ui::panel::PanelEvent::Held(held));
        return Task::none();
    }
    if let Message::GuideKey(key) = message {
        return state
            .guide
            .as_mut()
            .map_or_else(Task::none, |g| g.key(key, Message::ChangeKeys));
    }

    if let Some(g) = &state.guide
        && (matches!(message, Message::Escape | Message::ChangeKeys)
            || matches!(message,Message::Blur(id) if id==g.id))
    {
        shared.guide_reports(tessera_ui::panel::PanelEvent::dismissal(matches!(
            message,
            Message::ChangeKeys
        )));
        let id = g.id;
        crate::a11y::adapter::detach(id);
        state.guide = None;
        return Task::done(Message::RemoveWindow(id));
    }
    if !matches!(message, Message::Tick) {
        return Task::none();
    }
    let mut batch = shared.take_queue();
    shared.tick();
    batch.append(&mut shared.take_queue());
    let mut tasks = Vec::new();
    for queued in batch {
        match queued {
            Queued::Guide(panel) => {
                let look = tessera_ui::hud::HUD_CARD;
                let placed = panel.and_then(|placed| {
                    let (panel, area) = *placed;
                    let canvas = panel.scene(&[]);
                    let dimensions = (canvas.width, canvas.height);
                    let (size, _) = crate::shell::guide::window_frame(dimensions, area, &look)?;
                    Some((panel, canvas, size))
                });
                if let Some((panel, canvas, size)) = placed {
                    let tree = crate::a11y::guide(
                        &panel.title,
                        &canvas,
                        state.guide.as_ref().is_some_and(|g| g.focused),
                    );
                    if let Some(g) = &mut state.guide {
                        crate::a11y::adapter::update(g.id, tree);
                        g.canvas = canvas;
                        g.direction = panel.direction;
                    } else {
                        let (id, task) = Message::layershell_open(NewLayerShellSettings {
                            size: Some((size.width as u32, size.height as u32)),
                            anchor: Anchor::empty(),
                            // Zero: the compositor centres the panel in the work area.
                            exclusive_zone: Some(0),
                            keyboard_interactivity: KeyboardInteractivity::OnDemand,
                            events_transparent: false,
                            ..overlay_settings()
                        });
                        let mut guide =
                            crate::shell::guide::GuideWindow::new(id, panel.title, canvas, look);
                        guide.direction = panel.direction;
                        state.guide = Some(guide);
                        crate::a11y::adapter::attach_surface(id, tree, Arc::clone(shared));
                        tasks.push(task);
                    }
                } else if let Some(g) = state.guide.take() {
                    crate::a11y::adapter::detach(g.id);
                    tasks.push(Task::done(Message::RemoveWindow(g.id)));
                }
            }
            Queued::Quit => tasks.push(iced::exit()),
            Queued::Cmd(command) => {
                let show = if let HudCommand::Show(id, _) = &command {
                    Some((*id, state.slots.contains_key(id)))
                } else {
                    None
                };
                tasks.extend(apply(state, command));
                if let Some((id, existing)) = show
                    && let Some(slot) = state.slots.get(&id)
                {
                    let tree = slot.view.accessibility(pointer_rect(slot));
                    if existing {
                        crate::a11y::adapter::update_card(slot.window, tree);
                    } else {
                        crate::a11y::adapter::attach_surface(slot.window, tree, Arc::clone(shared));
                    }
                }
            }
            // The layer-shell daemon hosts the HUD only: a window needs the preferences process
            // of the two-process design (add-iced-preferences-window, task 1.4). Never silent.
            Queued::Pane(command) => eprintln!("{}", refused_pane(&command)),
            Queued::Action(window, request) if state.windows.contains_key(&window) => {
                let id = state.windows[&window];
                if let Some(slot) = state.slots.get(&id)
                    && slot.view.activate_requested_button(request)
                {
                    tasks.extend(apply(state, HudCommand::Destroy(id)));
                }
            }
            Queued::Action(window, request) => {
                if state.guide.as_ref().is_some_and(|g| {
                    g.id == window
                        && request.target_tree == accesskit::TreeId::ROOT
                        && crate::a11y::guide_press(&g.canvas, request.target_node, request.action)
                }) {
                    tasks.push(Task::done(Message::ChangeKeys));
                }
            }
        }
    }
    for slot in state.slots.values_mut() {
        if let Some(comparison) = &mut slot.view.comparison {
            comparison.poll();
        }
    }
    let now = Instant::now();
    let expired: Vec<u64> = state
        .slots
        .iter()
        .filter(|(_, slot)| slot.deadline.is_some_and(|deadline| deadline <= now))
        .map(|(id, _)| *id)
        .collect();
    for id in expired {
        tasks.extend(apply(state, HudCommand::Destroy(id)));
    }
    Task::batch(tasks)
}

fn apply(state: &mut State, command: HudCommand) -> Option<Task<Message>> {
    match command {
        HudCommand::Show(id, view) => {
            let now = Instant::now();
            if let Some(slot) = state.slots.get_mut(&id) {
                slot.view = *view;
                slot.shown = now;
                slot.regenerate();
                return slot.size.map(|_| input_region(slot));
            }
            Some(Task::done(open_card(state, id, *view, now)))
        }
        HudCommand::Destroy(id) => {
            let slot = state.slots.remove(&id)?;
            crate::a11y::adapter::detach(slot.window);
            state.windows.remove(&slot.window);
            Some(Task::done(Message::RemoveWindow(slot.window)))
        }
        HudCommand::SetTimeout(id, timeout) => {
            state.slots.get_mut(&id)?.deadline = Instant::now().checked_add(timeout);
            None
        }
        // The layer surface places itself on its output; the core gives `Surface` no origin.
        HudCommand::PlaceWithin(..) => None,
    }
}

fn open_card(state: &mut State, id: u64, view: HudView, shown: Instant) -> Message {
    let window = window::Id::unique();
    state.windows.insert(window, id);
    state.slots.insert(
        id,
        Slot {
            size: None,
            view,
            window,
            shown,
            deadline: None,
            scale: 1.0,
            dark: true,
        },
    );
    Message::NewLayerShell {
        settings: overlay_settings(),
        id: window,
    }
}

fn pointer_rect(slot: &Slot) -> Option<Rect> {
    slot.size
        .filter(|_| slot.view.press.enabled())
        .and_then(|size| Rect::new(0, 0, size.width as u32, size.height as u32))
        .and_then(|area| hud_draw::card_geometry(&slot.view, area))
}

fn input_region(slot: &Slot) -> Task<Message> {
    region(slot.window, pointer_rect(slot))
}

/// Only `rect` of the surface takes the pointer.
fn region(id: window::Id, rect: Option<Rect>) -> Task<Message> {
    Task::done(Message::SetInputRegion {
        id,
        callback: iced_layershell::actions::ActionCallback::new(move |region| {
            if let Some(r) = rect {
                region.add(r.x(), r.y(), r.width() as i32, r.height() as i32);
            }
        }),
    })
}

fn view(state: &State, window: window::Id) -> Element<'_, Message> {
    if let Some(g) = state.guide.as_ref().filter(|g| g.id == window) {
        return crate::shell::guide::guide_view(g, Message::ChangeKeys);
    }
    let Some(slot) = state
        .windows
        .get(&window)
        .and_then(|id| state.slots.get(id))
    else {
        return text("").into();
    };
    let mut card = slot.view.clone();
    card.scale = slot.scale;
    let age = slot.shown.elapsed();
    responsive(move |size| card_in(&card, age, size, window)).into()
}

/// The card at its place inside an overlay of `size`, or nothing when the core says it does
/// not fit.
fn card_in(
    card: &HudView,
    age: Duration,
    size: iced::Size,
    window: window::Id,
) -> Element<'static, Message> {
    let place = Rect::new(0, 0, size.width as u32, size.height as u32)
        .and_then(|work| hud_draw::card_geometry(card, work));
    let Some(place) = place else {
        return text("").into();
    };
    let content = hud_draw::card_element(card, age, |index| {
        Message::Press(window, card.press.clone(), index)
    });
    let mark = card.card.badge(place, card.direction);
    hud_draw::placed(content, place, mark, hud_draw::card_alpha(card, age))
}

/// What the daemon reports for a window command it cannot host.
fn refused_pane(command: &crate::shell::PaneCommand) -> String {
    let what = match command {
        crate::shell::PaneCommand::Show { .. } => "show a window",
        crate::shell::PaneCommand::Close(_) | crate::shell::PaneCommand::CloseAll => {
            "close a window"
        }
        crate::shell::PaneCommand::Raise(_) => "bring a window back",
        crate::shell::PaneCommand::Focus(..) => "focus a control",
        crate::shell::PaneCommand::Copy(_) => "copy to the clipboard",
    };
    format!(
        "tessera-ui-iced: the layer-shell daemon cannot {what}; preferences need their own process"
    )
}

#[cfg(test)]
mod tests;
