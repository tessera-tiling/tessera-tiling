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

use iced::widget::{container, responsive, text};
use iced::{Color, Element, Length, Padding, Subscription, Task, time, window};
use iced_layershell::build_pattern::daemon;
use iced_layershell::reexport::{
    Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption,
};
use iced_layershell::settings::{LayerShellSettings, Settings, StartMode};
use iced_layershell::to_layer_message;

use tessera_core::geometry::Rect;

use crate::hud_draw;
use crate::shell::{HudCommand, HudView, Queued, Shared, TICK};

/// The layer-shell namespace compositors list the overlay under.
const NAMESPACE: &str = "tessera-hud";

#[to_layer_message(multi)]
#[derive(Clone, Debug)]
enum Message {
    Press(window::Id, tessera_ui::hud::HudPress, usize),
    CardKey(window::Id, hud_draw::CardInput),
    Sized(window::Id, iced::Size),
    Held(iced::keyboard::Modifiers),
    GuideKey(crate::shell::guide::GuideKey),
    ChangeKeys,
    Escape,
    Blur(window::Id),
    Tick,
}

/// One HUD card on screen.
struct Slot {
    size: Option<iced::Size>,
    view: HudView,
    window: window::Id,
    shown: Instant,
    deadline: Option<Instant>,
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
    .subscription(|_state: &State| -> Subscription<Message> {
        Subscription::batch([
            time::every(TICK).map(|_| Message::Tick),
            window::resize_events().map(|(id, size)| Message::Sized(id, size)),
            iced::event::listen_with(|event, _, window| {
                crate::hud_draw::key(event).map(|key| Message::CardKey(window, key))
            }),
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
                _ => None,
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
    if let Message::CardKey(window, input) = message {
        if let Some(slot) = state
            .windows
            .get(&window)
            .and_then(|id| state.slots.get_mut(id))
        {
            slot.view.input(window, input);
        }
        return Task::none();
    }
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
        slot.size = Some(size);
        return input_region(slot);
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
        shared.guide_reports(if matches!(message, Message::ChangeKeys) {
            tessera_ui::panel::PanelEvent::Change
        } else {
            tessera_ui::panel::PanelEvent::Closed
        });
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
                if let Some((panel, area)) = panel.map(|placed| *placed) {
                    let canvas = panel.scene(&[]);
                    let tree = crate::a11y::guide(
                        &panel.title,
                        &canvas,
                        state.guide.as_ref().is_some_and(|g| g.focused),
                    );
                    if let Some(g) = &mut state.guide {
                        crate::a11y::adapter::update(g.id, tree);
                        g.canvas = canvas;
                    } else {
                        let (size, _) = crate::shell::guide::frame(&canvas, area);
                        let (id, task) = Message::layershell_open(NewLayerShellSettings {
                            size: Some((size.width as u32, size.height as u32)),
                            anchor: Anchor::empty(),
                            // Zero: the compositor centres the panel in the work area.
                            exclusive_zone: Some(0),
                            keyboard_interactivity: KeyboardInteractivity::OnDemand,
                            events_transparent: false,
                            ..overlay_settings()
                        });
                        state.guide = Some(crate::shell::guide::GuideWindow::new(
                            id,
                            panel.title,
                            canvas,
                        ));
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
                    let tree = slot.view.accessibility();
                    if existing {
                        crate::a11y::adapter::update(slot.window, tree);
                    } else {
                        crate::a11y::adapter::attach_surface(slot.window, tree, Arc::clone(shared));
                    }
                }
            }
            // The layer-shell daemon hosts the HUD only: a window needs the preferences process
            // of the two-process design (add-iced-preferences-window, task 1.4). Never silent.
            Queued::Pane(command) => eprintln!("{}", refused_pane(&command)),
            Queued::Action(window, request) if state.windows.contains_key(&window) => {
                if let Some(slot) = state.slots.get_mut(&state.windows[&window]) {
                    slot.view.request(window, request);
                }
            }
            Queued::Action(window, request) => {
                if state.guide.as_ref().is_some_and(|g| {
                    crate::a11y::guide_press(&g.canvas, request.target_node, request.action)
                }) {
                    tasks.push(Task::done(Message::ChangeKeys));
                }
            }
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
                return slot.size.map(|_| input_region(slot));
            }
            let settings = card_settings(&view);
            let (window, task) = Message::layershell_open(settings);
            state.windows.insert(window, id);
            state.slots.insert(
                id,
                Slot {
                    size: None,
                    view: *view,
                    window,
                    shown: now,
                    deadline: None,
                },
            );
            Some(task)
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

fn card_settings(view: &HudView) -> NewLayerShellSettings {
    let mut settings = overlay_settings();
    if view.press.enabled() {
        settings.keyboard_interactivity = KeyboardInteractivity::OnDemand;
    }
    settings
}

fn pointer_rect(slot: &Slot) -> Option<Rect> {
    slot.size
        .filter(|_| slot.view.press.enabled())
        .and_then(|size| Rect::new(0, 0, size.width as u32, size.height as u32))
        .and_then(|area| hud_draw::card_geometry(&slot.view, area))
}

fn input_region(slot: &Slot) -> Task<Message> {
    let rect = pointer_rect(slot);
    Task::done(Message::SetInputRegion {
        id: slot.window,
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
    let card = slot.view.clone();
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
    let fitted = Rect::new(0, 0, size.width as u32, size.height as u32)
        .and_then(|work| hud_draw::card_geometry(card, work));
    let Some(rect) = fitted else {
        return text("").into();
    };
    let placed = container(hud_draw::card_element(card, age, |index| {
        Message::Press(window, card.press.clone(), index)
    }))
    .width(rect.width() as f32)
    .height(rect.height() as f32);
    container(placed)
        .padding(Padding {
            top: rect.y().max(0) as f32,
            left: rect.x().max(0) as f32,
            ..Padding::ZERO
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// What the daemon reports for a window command it cannot host.
fn refused_pane(command: &crate::shell::PaneCommand) -> String {
    let what = match command {
        crate::shell::PaneCommand::Show { .. } => "show a window",
        crate::shell::PaneCommand::Close(_) | crate::shell::PaneCommand::CloseAll => {
            "close a window"
        }
        crate::shell::PaneCommand::Copy(_) => "copy to the clipboard",
    };
    format!(
        "tessera-ui-iced: the layer-shell daemon cannot {what}; preferences need their own process"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn card_motion_tracks_each_show() {
        let mut state = State::default();
        crate::runtime::check_card_motion(tessera_ui::hud::HudPlacement::Surface, |shared| {
            for queued in shared.take_queue() {
                if let Queued::Cmd(command) = queued {
                    let _ = apply(&mut state, command);
                }
            }
            let slot = state.slots.values().next().expect("one card");
            (slot.view.clone(), slot.deadline.expect("the card expires"))
        });
    }

    /// The card never takes the keyboard or a click: the focused window keeps both.
    #[test]
    fn overlay_is_click_through_and_never_takes_the_keyboard() {
        let settings = overlay_settings();
        assert!(
            settings.events_transparent,
            "a click reaches the window below"
        );
        assert!(
            matches!(settings.keyboard_interactivity, KeyboardInteractivity::None),
            "the focused window keeps the keyboard"
        );
        assert!(
            matches!(settings.layer, Layer::Overlay),
            "the card floats above the windows it announces"
        );
    }

    #[test]
    fn a_button_takes_pointer_input_without_the_keyboard() {
        let input = tessera_ui::hud::HudInput::default();
        input.bind(Arc::new(|_| {}));
        let card = tessera_ui::working_set::Card {
            title: "Work".into(),
            placed: 1,
            total: 2,
            lines: vec![],
            action: Some("Cancel".into()),
            close: None,
            speak: true,
        };
        let press = input.arm(&card.tree());
        let view = HudView {
            labels: press.labels(&tessera_i18n::Localizer::with_locale("en")),
            press,
            ..plain_card()
        };
        let settings = card_settings(&view);
        let mut state = State::default();
        let _ = apply(&mut state, HudCommand::Show(7, Box::new(view)));
        let slot = state.slots.get_mut(&7).unwrap();
        slot.size = Some(iced::Size::new(1024.0, 768.0));
        assert!(pointer_rect(slot).is_some());
        assert!(matches!(
            settings.keyboard_interactivity,
            KeyboardInteractivity::None
        ));
    }

    fn plain_card() -> HudView {
        HudView {
            labels: vec![],
            speak: true,
            focus: None,
            reduced_motion: false,
            press: Default::default(),
            title: "Layout one".to_string(),
            detail: None,
            thumbnail: None,
            card: tessera_ui::hud::HUD_CARD,
        }
    }

    #[test]
    fn show_opens_one_surface_per_card_and_destroy_closes_it() {
        let view = plain_card();
        let mut state = State::default();
        assert!(apply(&mut state, HudCommand::Show(7, Box::new(view.clone()))).is_some());
        assert!(
            apply(&mut state, HudCommand::Show(7, Box::new(view))).is_none(),
            "the second show draws on the surface already open"
        );
        assert_eq!(state.slots.len(), 1);
        assert!(apply(&mut state, HudCommand::Destroy(7)).is_some());
        assert!(state.slots.is_empty() && state.windows.is_empty());
    }

    /// A window command is reported, never dropped without a word.
    #[test]
    fn a_window_command_is_reported_as_refused() {
        let message = refused_pane(&crate::shell::PaneCommand::Show {
            key: 1,
            parent: None,
            size: (1, 1),
            dark: false,
            items: Vec::new(),
        });
        assert!(message.contains("cannot show a window"), "{message}");
    }
}
