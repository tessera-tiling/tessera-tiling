// SPDX-License-Identifier: GPL-3.0-or-later
//! The iced daemon loop: hosts the HUD windows and pumps the timer/wake scheduler.
//!
//! [`run`] blocks the calling (main) thread like every provider's event loop.
//! Poller threads talk to it through [`Shared`]: commands land on a queue the
//! next tick drains.
//! shortcut: timer, wake and command latency is bounded by the 30 ms tick,
//! tighten when a caller measures it.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::window;
use iced::{Element, Subscription, Task, time};

use tessera_core::geometry::Rect;
use tessera_ui::hud::HudCard;
use tessera_ui::toolkit::component::Miniature;

use crate::a11y;
use crate::hud_draw;
use crate::platform;
use crate::surface_draw::{self, Drag, Item, Msg, Report, RowDrag};
use tessera_ui::toolkit::id::NodeId;

/// The title of a pane window, and the name of its accessibility root when the core names none.
pub(crate) const PANE_TITLE: &str = "Tessera";

/// How often the loop wakes when nothing else pokes it.
pub(crate) const TICK: Duration = Duration::from_millis(30);

/// What a HUD card draws, owned so the poller thread can hand it over.
#[derive(Clone, Debug)]
pub(crate) struct HudView {
    pub(crate) press: tessera_ui::hud::HudPress,
    pub(crate) title: String,
    pub(crate) detail: Option<String>,
    pub(crate) thumbnail: Option<Miniature>,
    pub(crate) card: HudCard,
}

/// A [`tessera_ui::HudSurface`] duty, queued for the loop thread.
#[derive(Clone, Debug)]
pub(crate) enum HudCommand {
    Show(u64, Box<HudView>),
    Destroy(u64),
    SetTimeout(u64, Duration),
    PlaceWithin(u64, Rect),
}

/// A window of the preferences surface (the window, a dialog or a toast), keyed by the
/// caller; showing a key again repaints its window, never opens a second one.
#[derive(Clone, Debug)]
pub(crate) enum PaneCommand {
    Show {
        key: u64,
        /// The key of the window this one is a modal dialog of: it opens centred over that
        /// window, which takes no input while it is open.
        parent: Option<u64>,
        size: (u32, u32),
        dark: bool,
        items: Vec<Item>,
    },
    Close(u64),
    /// Puts text on the system clipboard.
    Copy(String),
    /// Provider shutdown or a surface reconfigure: no window is left.
    CloseAll,
}

/// What a painted window reported, for the main thread to hand to its page.
#[derive(Clone, Debug)]
pub(crate) enum PaneEvent {
    Control(Msg),
    /// The reader dragged the cycle row `node` and dropped it onto the row `onto`.
    Drop {
        node: NodeId,
        onto: NodeId,
    },
    Escape,
    /// The reader closed the window of this pane key (title bar, window manager).
    Closed(u64),
    /// The system theme is dark.
    Dark(bool),
    /// A pane window changed size, in logical pixels.
    Resized(u64, u32, u32),
}

#[derive(Clone, Debug)]
pub(crate) enum Queued {
    Guide(Option<Box<tessera_ui::panel::Panel>>),
    Cmd(HudCommand),
    Pane(PaneCommand),
    /// An assistive technology's action on a node of a pane window.
    Action(window::Id, accesskit::ActionRequest),
    Quit,
}

#[derive(Clone, Debug)]
enum Message {
    ChangeKeys,
    Blur(window::Id),
    Press(window::Id, tessera_ui::hud::HudPress),
    Tick,
    Opened(window::Id),
    Sink,
    Control(window::Id, Msg),
    Drag(window::Id, Drag),
    /// The primary button came up in the window.
    Released(window::Id),
    /// The pointer left the window.
    Left(window::Id),
    Escape,
    Closed(window::Id),
    Moved(window::Id, iced::Point),
    Dark(bool),
    Resized(window::Id, iced::Size),
}

mod drag;
mod shared;
pub(crate) use shared::{Shared, register_wake};

/// One HUD card on screen.
struct Slot {
    view: HudView,
    area: Option<Rect>,
    window: Option<window::Id>,
    shown: Instant,
    deadline: Option<Instant>,
}

#[derive(Default)]
struct State {
    guide: Option<guide::GuideWindow>,
    slots: HashMap<u64, Slot>,
    windows: HashMap<window::Id, u64>,
    panes: Panes,
    /// The newest HUD window got its platform dress; a window the system had not named yet
    /// when it opened is dressed on a later tick.
    dressed: bool,
}

/// The painted windows: one per caller key, so a repaint never leaks a second window.
#[derive(Default)]
struct Panes {
    scenes: HashMap<u64, Scene>,
    windows: HashMap<window::Id, u64>,
}

struct Scene {
    dark: bool,
    items: Vec<Item>,
    window: Option<window::Id>,
    /// The pane key of the window this one is a dialog of.
    parent: Option<u64>,
    size: iced::Size,
    /// Where the window last reported it stands; unknown until it does.
    origin: Option<iced::Point>,
    /// The cycle row being dragged; a repaint keeps it.
    drag: Option<RowDrag>,
}

impl Panes {
    /// Stores the scene; the key's open window, if it has one (a repaint reuses it, with the
    /// frame it reported).
    fn show(
        &mut self,
        key: u64,
        parent: Option<u64>,
        size: iced::Size,
        dark: bool,
        items: Vec<Item>,
    ) -> Option<window::Id> {
        let open = self.scenes.get(&key).filter(|scene| scene.window.is_some());
        let window = open.and_then(|scene| scene.window);
        let origin = open.and_then(|scene| scene.origin);
        let drag = open.and_then(|scene| scene.drag.clone());
        let size = open.map_or(size, |scene| scene.size);
        self.scenes.insert(
            key,
            Scene {
                dark,
                items,
                window,
                parent,
                size,
                origin,
                drag,
            },
        );
        window
    }

    fn scene_of(&mut self, window: window::Id) -> Option<&mut Scene> {
        let key = self.windows.get(&window)?;
        self.scenes.get_mut(key)
    }

    fn moved(&mut self, window: window::Id, origin: iced::Point) {
        if let Some(scene) = self.scene_of(window) {
            scene.origin = Some(origin);
        }
    }

    fn resized(&mut self, window: window::Id, size: iced::Size) {
        if let Some(scene) = self.scene_of(window) {
            scene.size = size;
        }
    }

    /// Where a new window of `key` opens: centred over its parent's last known frame, or
    /// `None` (the screen's centre) without a parent or while that frame is unknown.
    fn origin_for(&self, key: u64) -> Option<iced::Point> {
        let scene = self.scenes.get(&key)?;
        let parent = self.scenes.get(&scene.parent?)?;
        let origin = parent.origin?;
        Some(iced::Point::new(
            origin.x + (parent.size.width - scene.size.width) / 2.0,
            origin.y + (parent.size.height - scene.size.height) / 2.0,
        ))
    }

    /// The open dialog that takes the input of `window` away, if any.
    fn modal_over(&self, window: window::Id) -> Option<window::Id> {
        let key = self.windows.get(&window)?;
        self.scenes
            .values()
            .filter(|scene| scene.parent == Some(*key))
            .find_map(|scene| scene.window)
    }

    fn opened(&mut self, key: u64, window: window::Id) {
        if let Some(scene) = self.scenes.get_mut(&key) {
            scene.window = Some(window);
            self.windows.insert(window, key);
        }
    }

    /// Drops the key's scene; the window to close, if one was open.
    fn close(&mut self, key: u64) -> Option<window::Id> {
        let window = self.scenes.remove(&key)?.window?;
        self.windows.remove(&window);
        Some(window)
    }

    /// Drops every scene; the windows to close.
    fn close_all(&mut self) -> Vec<window::Id> {
        self.scenes.clear();
        self.windows.drain().map(|(window, _)| window).collect()
    }
}

/// Runs the iced daemon until [`Shared::request_quit`], then returns `0`.
pub(crate) fn run(shared: Arc<Shared>) -> u8 {
    let update_shared = Arc::clone(&shared);
    let program = iced::daemon(
        || {
            let dark =
                iced::system::theme().map(|mode| Message::Dark(mode == iced::theme::Mode::Dark));
            (State::default(), dark)
        },
        move |state: &mut State, message: Message| update(state, message, &update_shared),
        view,
    )
    .default_font(crate::surface_draw::FONT)
    .title(|state: &State, window: window::Id| {
        if let Some(g) = state.guide.as_ref().filter(|g| g.id == window) {
            g.title.clone()
        } else if state.panes.windows.contains_key(&window) {
            PANE_TITLE.to_string()
        } else {
            "Tessera HUD".to_string()
        }
    })
    .theme(window_theme)
    .subscription(|state: &State| subscription(state));
    match program.run() {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// The theme of a pane window is its scene's, so the window behind the page follows the
/// scheme; any other window keeps the daemon's.
fn window_theme(state: &State, window: window::Id) -> Option<iced::Theme> {
    let key = state.panes.windows.get(&window)?;
    let scene = state.panes.scenes.get(key)?;
    Some(surface_draw::theme(scene.dark))
}

fn subscription(state: &State) -> Subscription<Message> {
    let _ = state;
    Subscription::batch([
        time::every(TICK).map(|_| Message::Tick),
        window::open_events().map(Message::Opened),
        window::close_events().map(Message::Closed),
        window::resize_events().map(|(id, size)| Message::Resized(id, size)),
        window::events().filter_map(|(id, event)| match event {
            window::Event::Unfocused => Some(Message::Blur(id)),
            window::Event::Moved(origin) => Some(Message::Moved(id, origin)),
            _ => None,
        }),
        iced::system::theme_changes().filter_map(theme_change),
        iced::event::listen_with(drag::pointer),
        iced::keyboard::listen().filter_map(|event| match event {
            iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                ..
            } => Some(Message::Escape),
            _ => None,
        }),
    ])
}

/// The scheme a system theme change sets. A change without a preference sets none: an X11
/// window reports one on opening, which would otherwise drop the dark the portal gave.
fn theme_change(mode: iced::theme::Mode) -> Option<Message> {
    match mode {
        iced::theme::Mode::Dark => Some(Message::Dark(true)),
        iced::theme::Mode::Light => Some(Message::Dark(false)),
        iced::theme::Mode::None => None,
    }
}

fn update(state: &mut State, message: Message, shared: &Arc<Shared>) -> Task<Message> {
    if let Some(g) = &state.guide {
        if matches!(message,Message::Opened(id) if id==g.id) {
            return Task::none();
        }
        if matches!(message, Message::Escape | Message::ChangeKeys)
            || matches!(message,Message::Blur(id)|Message::Closed(id) if id==g.id)
        {
            *shared.guide_event.lock().unwrap() = Some(if matches!(message, Message::ChangeKeys) {
                tessera_ui::panel::PanelEvent::Change
            } else {
                tessera_ui::panel::PanelEvent::Closed
            });
            return guide::apply_guide(state, None);
        }
    }
    if let Message::Press(window, press) = message {
        if let Some(id) = state.windows.get(&window).copied()
            && press.activate()
        {
            return apply(state, HudCommand::Destroy(id)).unwrap_or_else(Task::none);
        }
        return Task::none();
    }
    if let Message::Closed(window) = message {
        a11y::adapter::detach(window);
        // A window the daemon closed itself (or a HUD) is no pane event.
        if let Some(key) = state.panes.windows.remove(&window) {
            state.panes.scenes.remove(&key);
            shared
                .events
                .lock()
                .expect("events")
                .push_back(PaneEvent::Closed(key));
        }
        return Task::none();
    }
    if let Message::Resized(window, size) = message {
        if let Some(key) = state.panes.windows.get(&window) {
            let event = PaneEvent::Resized(*key, size.width as u32, size.height as u32);
            shared.events.lock().expect("events").push_back(event);
            state.panes.resized(window, size);
        } else {
            // A resize can drop what the dress set, so it is applied again.
            state.dressed = platform::dress_hud_window(
                state.slots.values().any(|slot| slot.view.press.enabled()),
            );
        }
        return Task::none();
    }
    if let Message::Moved(window, origin) = message {
        state.panes.moved(window, origin);
        return Task::none();
    }
    if let Message::Control(window, _) | Message::Drag(window, _) = &message
        && let Some(dialog) = state.panes.modal_over(*window)
    {
        // The window under an open dialog takes no input: the dialog comes forward instead.
        return window::gain_focus(dialog);
    }
    if drag::route(state, &message, shared) {
        return Task::none();
    }
    let reported = match &message {
        Message::Escape => Some(PaneEvent::Escape),
        Message::Control(_, msg) => Some(PaneEvent::Control(msg.clone())),
        Message::Dark(dark) => Some(PaneEvent::Dark(*dark)),
        _ => None,
    };
    if let Some(event) = reported {
        shared.events.lock().expect("events").push_back(event);
        return Task::none();
    }
    if let Message::Opened(window) = message {
        // Only the HUD is dressed see-through and click-through; a painted window keeps its
        // frame and its focus.
        if !state.panes.windows.contains_key(&window) {
            state.dressed = platform::dress_hud_window(
                state.slots.values().any(|slot| slot.view.press.enabled()),
            );
        }
        return Task::none();
    }
    if !state.dressed && !state.windows.is_empty() {
        state.dressed =
            platform::dress_hud_window(state.slots.values().any(|slot| slot.view.press.enabled()));
    }
    let mut tasks = Vec::new();
    let mut batch = shared.take_queue();
    if matches!(message, Message::Tick) {
        shared.tick();
        batch.append(&mut shared.take_queue());
    }
    for queued in batch {
        match queued {
            Queued::Guide(panel) => tasks.push(guide::apply_guide(state, panel.map(|p| *p))),
            Queued::Quit => tasks.push(iced::exit()),
            Queued::Pane(command) => tasks.push(apply_pane(&mut state.panes, command, shared)),
            Queued::Action(window, request) => {
                // Replayed as the control a pointer press sends, so the modal rule holds.
                let msg = state.panes.scene_of(window).and_then(|scene| {
                    a11y::input(&scene.items, request.target_node, request.action)
                });
                if let Some(msg) = msg {
                    tasks.push(update(state, Message::Control(window, msg), shared));
                }
            }
            Queued::Cmd(command) => {
                if let Some(task) = apply(state, command) {
                    tasks.push(task);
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
        if let Some(task) = apply(state, HudCommand::Destroy(id)) {
            tasks.push(task);
        }
    }
    Task::batch(tasks)
}

fn apply(state: &mut State, command: HudCommand) -> Option<Task<Message>> {
    match command {
        HudCommand::Show(id, view) => {
            state.dressed = false;
            let now = Instant::now();
            let area = state.slots.get(&id).and_then(|slot| slot.area);
            let slot = state.slots.entry(id).or_insert(Slot {
                view: (*view).clone(),
                area,
                window: None,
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
            state.windows.remove(&window);
            Some(window::close(window))
        }
        HudCommand::SetTimeout(id, timeout) => {
            let slot = state.slots.get_mut(&id)?;
            slot.deadline = Some(Instant::now() + timeout);
            None
        }
        HudCommand::PlaceWithin(id, area) => {
            let slot = state.slots.get_mut(&id)?;
            slot.area = Some(area);
            Some(place(state, id))
        }
    }
}

fn apply_pane(panes: &mut Panes, command: PaneCommand, shared: &Arc<Shared>) -> Task<Message> {
    match command {
        PaneCommand::Show {
            key,
            parent,
            size,
            dark,
            items,
        } => {
            let size = iced::Size::new(size.0 as f32, size.1 as f32);
            let tree = a11y::tree(&items, PANE_TITLE, parent.is_some());
            // A repaint never resizes the window: the reader owns its size, and a stale size
            // here fights the reader's drag.
            if let Some(window) = panes.show(key, parent, size, dark, items) {
                a11y::adapter::update(window, tree);
                return Task::none();
            }
            let position = panes
                .origin_for(key)
                .map_or(window::Position::Centered, window::Position::Specific);
            // Hidden until the accessibility adapter is attached: the Windows adapter refuses a
            // window that was ever visible, the macOS one a view anything observed.
            let (window, task) = window::open(window::Settings {
                size,
                position,
                visible: false,
                ..window::Settings::default()
            });
            panes.opened(key, window);
            let shared = Arc::clone(shared);
            task.then(move |window| {
                let (tree, shared) = (tree.clone(), Arc::clone(&shared));
                window::run(window, move |handle| {
                    a11y::adapter::attach(handle, window, tree, shared);
                })
                .then(move |()| window::set_mode(window, window::Mode::Windowed))
                // Where it landed, for a dialog that opens over it later.
                .chain(window::position(window).map(move |origin| {
                    origin.map_or(Message::Sink, |at| Message::Moved(window, at))
                }))
            })
        }
        PaneCommand::Copy(text) => iced::clipboard::write(text),
        PaneCommand::Close(key) => panes.close(key).map_or_else(Task::none, close),
        PaneCommand::CloseAll => Task::batch(panes.close_all().into_iter().map(close)),
    }
}

/// Closes a pane window, its accessibility adapter first.
fn close(window: window::Id) -> Task<Message> {
    a11y::adapter::detach(window);
    window::close(window)
}

/// Opens or moves the card's window to the rectangle the card fits in.
fn place(state: &mut State, id: u64) -> Task<Message> {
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
fn hud_window_settings(origin: iced::Point, size: iced::Size) -> window::Settings {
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

pub(crate) mod guide;
fn view(state: &State, window: window::Id) -> Element<'_, Message> {
    if let Some(g) = state.guide.as_ref().filter(|g| g.id == window) {
        return guide::guide_view(g, Message::ChangeKeys);
    }
    if let Some(scene) = state
        .panes
        .windows
        .get(&window)
        .and_then(|key| state.panes.scenes.get(key))
    {
        return iced::widget::themer(
            Some(surface_draw::theme(scene.dark)),
            surface_draw::element(&scene.items, scene.dark, scene.drag.as_ref()).map(
                move |report| match report {
                    Report::Control(msg) => Message::Control(window, msg),
                    Report::Drag(step) => Message::Drag(window, step),
                },
            ),
        )
        .into();
    }
    let Some(slot) = state
        .windows
        .get(&window)
        .and_then(|id| state.slots.get(id))
    else {
        return iced::widget::text("").into();
    };
    let card = hud_draw::card_element(&slot.view, slot.shown.elapsed());
    if slot.view.press.enabled() {
        iced::widget::mouse_area(card)
            .on_press(Message::Press(window, slot.view.press.clone()))
            .into()
    } else {
        card
    }
}

#[cfg(test)]
mod tests;
