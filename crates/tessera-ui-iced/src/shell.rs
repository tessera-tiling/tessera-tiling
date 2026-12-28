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
use iced::{Element, Task};

use tessera_core::geometry::Rect;
use tessera_ui::hud::HudCard;
use tessera_ui::toolkit::component::{Level, Miniature};

use crate::a11y;
use crate::hud_draw;
use crate::platform;
use crate::surface_draw::{self, Drag, Item, Msg, Report, RowDrag};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::recorder::RawKeyStroke;

use tessera_ui::application::ICED_PANE_TITLE as PANE_TITLE;

pub(crate) use tessera_ui::application::ICED_TICK as TICK;

#[derive(Clone, Debug)]
pub(crate) struct HudComparison {
    pub(crate) frames: Option<
        std::sync::Arc<tessera_ui::preview::artwork::PreparedSwap<iced::widget::image::Handle>>,
    >,
    pub(crate) captions: [String; 2],
    pub(crate) names: [String; 2],
    pub(crate) descriptions: [String; 2],
    pub(crate) source: Option<SwapSource>,
}

#[derive(Clone, Debug)]
pub(crate) struct SwapSource {
    pub(crate) pictures: [Miniature; 2],
    pub(crate) drawn: tessera_ui::toolkit::drawn::DrawnValues,
    pub(crate) reduced_motion: bool,
    pub(crate) pending: Arc<
        std::sync::Mutex<
            Option<
                std::sync::mpsc::Receiver<
                    Option<tessera_ui::preview::artwork::PreparedSwap<iced::widget::image::Handle>>,
                >,
            >,
        >,
    >,
}

impl SwapSource {
    fn request(&self, width: u32, scale: f32) {
        let source = self.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        *self.pending.lock().expect("preview receiver") = Some(receiver);
        std::thread::spawn(move || {
            let width = (width as f32 * scale).round() as u32;
            let height = (f64::from(width) * tessera_ui::hud::SWAP_PICTURE_ASPECT).round() as u32;
            let frames = tessera_ui::preview::artwork::PreparedSwap::for_hud(
                &source.pictures[0],
                &source.pictures[1],
                &source.drawn,
                (width, height),
                tessera_ui::hud::HUD_SCHEME.is_dark(),
                source.reduced_motion,
            )
            .and_then(|frames| {
                frames.map(|frame| {
                    let image = frame.pixels;
                    Some(iced::widget::image::Handle::from_rgba(
                        image.width.try_into().ok()?,
                        image.height.try_into().ok()?,
                        image.rgba,
                    ))
                })
            });
            let _ = sender.send(frames);
        });
    }
}

impl HudComparison {
    pub(crate) fn request(&self, card: &HudCard, area: Rect, scale: f32) {
        if let Some(source) = &self.source {
            let room = tessera_ui::hud::fit_swap_card(card, area, None).text_room;
            if let Some(width) = tessera_ui::hud::swap_picture_width(room) {
                source.request(width, scale);
            }
        }
    }

    pub(crate) fn poll(&mut self) {
        let Some(source) = &self.source else { return };
        let mut pending = source.pending.lock().expect("preview receiver");
        if let Some(result) = pending
            .as_ref()
            .and_then(|receiver| receiver.try_recv().ok())
        {
            if let Some(frames) = result {
                self.frames = Some(Arc::new(frames));
            }
            *pending = None;
        }
    }
}

/// What a HUD card draws, owned so the poller thread can hand it over.
#[derive(Clone, Debug)]
pub(crate) struct HudView {
    pub(crate) labels: Vec<String>,
    pub(crate) speak: bool,
    pub(crate) reduced_motion: bool,
    pub(crate) press: tessera_ui::hud::HudPress,
    /// The whole announcement, as a screen reader says it.
    pub(crate) said: String,
    pub(crate) title: String,
    /// The level whose sign stands before the title.
    pub(crate) sign: Option<Level>,
    /// The side where reading starts, at which the badge stands.
    pub(crate) direction: tessera_i18n::TextDirection,
    pub(crate) detail: Option<String>,
    pub(crate) thumbnail: Option<Miniature>,
    pub(crate) comparison: Option<HudComparison>,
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
    /// Move focus within an existing pane without activating its window.
    Focus(u64, NodeId),
    /// Puts text on the system clipboard.
    Copy(String),
    /// Provider shutdown or a surface reconfigure: no window is left.
    CloseAll,
}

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

#[derive(Clone, Debug)]
pub(crate) enum Queued {
    Guide(Option<Box<guide::Placed>>),
    Cmd(HudCommand),
    Pane(PaneCommand),
    /// An assistive technology's action on a node of a pane window.
    Action(window::Id, accesskit::ActionRequest),
    Quit,
}

#[derive(Clone, Debug)]
enum Message {
    Press(window::Id, tessera_ui::hud::HudPress, usize),
    GuideKey(guide::GuideKey),
    PaneKey(window::Id, iced::keyboard::key::Named, bool),
    Focused(window::Id),
    CheckEntry(window::Id, bool),
    EntryFocus(window::Id, Option<NodeId>),
    Held(iced::keyboard::Modifiers),
    ChangeKeys,
    Blur(window::Id),
    Rescaled(window::Id, f32),
    Tick(Instant),
    Opened(window::Id),
    /// The accessibility adapter of a card's window is attached.
    Attached(window::Id),
    /// The window of the guide is on the screen.
    Hold(window::Id),
    Sink,
    Hover(NodeId, bool),
    Control(window::Id, Msg),
    /// The box of a stepper reads this text, which does not count yet.
    Typing(window::Id, NodeId, String),
    Drag(window::Id, Drag),
    /// The primary button came up in the window.
    Released(window::Id),
    /// The pointer left the window.
    Left(window::Id),
    CheckUndo,
    Undo,
    Escape,
    Chord(RawKeyStroke),
    Closed(window::Id),
    Moved(window::Id, iced::Point),
    Dark(bool),
    Resized(window::Id, iced::Size),
}

mod card_window;
mod drag;
mod events;
mod focus;
mod menu;
#[cfg(test)]
pub(crate) use focus::next_focus;
pub(crate) mod guide;
mod pane;
mod shared;
mod stepper;
mod view;
mod welcome;
use card_window::{Slot, apply, shape};
use events::{subscription, undo_target};
use pane::apply_pane;
pub(crate) use shared::{Shared, register_wake};
use view::{view, window_theme};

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
    menu: Option<usize>,
    focus: Option<NodeId>,
    /// The stepper whose box holds a text that does not count yet, and that text; a repaint
    /// keeps it.
    typed: Option<(NodeId, String)>,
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
        let typed = open.and_then(|scene| scene.typed.clone());
        let size = open.map_or(size, |scene| scene.size);
        self.scenes.insert(
            key,
            Scene {
                menu: None,
                focus: focus::initial(&items, open.and_then(|scene| scene.focus.as_ref())),
                dark,
                items,
                window,
                parent,
                size,
                origin,
                drag,
                typed: None,
            },
        );
        self.keep_typed(key, typed);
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
        } else if state.badge_view(window).is_some() {
            // Not the title of a card, by which the dress finds those.
            String::new()
        } else {
            tessera_ui::application::ICED_HUD_TITLE.to_owned()
        }
    })
    .theme(window_theme)
    // A card shows the desktop around it; a pane paints its own ground.
    .style(|_: &State, theme: &iced::Theme| iced::theme::Style {
        background_color: iced::Color::TRANSPARENT,
        ..iced::theme::Base::base(theme)
    })
    .subscription(|_: &State| subscription());
    match program.run() {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

fn update(state: &mut State, message: Message, shared: &Arc<Shared>) -> Task<Message> {
    if let Message::Rescaled(id, scale) = message {
        a11y::adapter::rescale(id, scale);
        if let Some(slot) = state
            .windows
            .get(&id)
            .and_then(|key| state.slots.get_mut(key))
        {
            if slot.scale != scale {
                slot.scale = scale;
                slot.regenerate();
            }
        }
        return Task::none();
    }
    if let Message::Tick(due) = message
        && shared.stale(due)
    {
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
    if matches!(message, Message::CheckUndo) {
        let mut checks = state
            .panes
            .scenes
            .values()
            .flat_map(|scene| scene.items.iter())
            .filter(|item| item.widget.takes_text())
            .map(|item| iced::widget::operation::is_focused(item.id.to_string()))
            .peekable();
        if checks.peek().is_none() {
            return Task::done(undo_target(&[]));
        }
        return Task::batch(checks)
            .collect()
            .map(|focus| undo_target(&focus));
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
    if let Message::Focused(window) = message {
        if let Some(guide) = state.guide.as_mut().filter(|guide| guide.id == window) {
            guide.received_focus = true;
        }
        a11y::adapter::window_focus(window, true);
        return Task::none();
    }
    if let Message::Blur(window) = message {
        a11y::adapter::window_focus(window, false);
    }
    if let Message::CheckEntry(window, _) | Message::EntryFocus(window, _) = &message {
        state.panes.dismiss_menu(&message);
        if state.guide.is_none()
            && state.panes.modal_over(*window).is_none()
            && let Some(scene) = state.panes.scene_of(*window)
        {
            if let Message::EntryFocus(_, id) = &message {
                return scene.sync_entry(*window, id.as_ref());
            } else {
                return scene.check_entry(*window);
            }
        }
        return Task::none();
    }
    if let Message::PaneKey(window, key, shift) = message {
        if state.guide.is_none()
            && state.panes.modal_over(window).is_none()
            && let Some(scene) = state.panes.scene_of(window)
        {
            return scene.key(window, key, shift);
        }
        return Task::none();
    }
    if let Message::GuideKey(key) = message {
        return state
            .guide
            .as_mut()
            .map_or_else(Task::none, |g| g.key(key, Message::ChangeKeys));
    }

    if let Some(g) = &state.guide {
        if matches!(message,Message::Opened(id) if id==g.id) {
            return Task::none();
        }
        if matches!(message, Message::Escape | Message::ChangeKeys)
            || matches!(message, Message::Closed(id) if id == g.id)
            || matches!(message, Message::Blur(id) if id == g.id && tessera_ui::panel::PanelEvent::deactivated(g.received_focus, false).is_some())
        {
            shared.guide_reports(tessera_ui::panel::PanelEvent::dismissal(matches!(
                message,
                Message::ChangeKeys
            )));
            return guide::apply_guide(state, None, shared);
        }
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
            card_window::dress(state);
            return shape(state, window);
        }
        return Task::none();
    }
    if let Message::Moved(window, origin) = message {
        state.panes.moved(window, origin);
        return Task::none();
    }
    if let Message::Control(window, _) | Message::Typing(window, ..) | Message::Drag(window, _) =
        &message
        && let Some(dialog) = state.panes.modal_over(*window)
    {
        // The window under an open dialog takes no input: the dialog comes forward instead.
        return window::gain_focus(dialog);
    }
    if state.panes.dismiss_menu(&message)
        || state.panes.typing(&message)
        || drag::route(state, &message, shared)
    {
        return Task::none();
    }
    let reported = match &message {
        Message::Hover(node, held) => Some(PaneEvent::Hover(node.clone(), *held)),
        Message::Undo => {
            let scene = state.panes.scenes.get(&crate::runtime::PREFERENCES_PANE);
            Some(PaneEvent::Undo(scene.and_then(|s| s.focus.clone())))
        }
        Message::Escape => Some(PaneEvent::Escape),
        Message::Chord(stroke) => Some(PaneEvent::Chord(*stroke)),
        Message::Control(_, msg) => Some(PaneEvent::Control(msg.clone())),
        Message::Dark(dark) => {
            for slot in state.slots.values_mut() {
                if slot.dark != *dark {
                    slot.dark = *dark;
                    slot.regenerate();
                }
            }
            Some(PaneEvent::Dark(*dark))
        }
        _ => None,
    };
    if let Some(event) = reported {
        shared.events.lock().expect("events").push_back(event);
        return Task::none();
    }
    if let Message::Attached(window) = message {
        let shown = card_window::show_attached(state, window);
        return shown.chain(shape(state, window));
    }
    if let Message::Hold(window) = message {
        return shape(state, window);
    }
    if let Message::Opened(window) = message {
        if let Some(slot) = state
            .windows
            .get(&window)
            .and_then(|id| state.slots.get(id))
        {
            a11y::adapter::expect(window, slot.view.accessibility(card_window::own_rect(slot)));
            return a11y::adapter::attach(window, Arc::clone(shared))
                .map(move |_| Message::Attached(window));
        }
        return Task::none();
    }
    if !state.dressed {
        card_window::dress(state);
    }
    let mut tasks = Vec::new();
    let mut batch = shared.take_queue();
    if matches!(message, Message::Tick(_)) {
        shared.tick();
        batch.append(&mut shared.take_queue());
    }
    for queued in batch {
        match queued {
            Queued::Guide(panel) => {
                tasks.push(guide::apply_guide(state, panel.map(|p| *p), shared))
            }
            // Windows looks for the end of the loop only after its next message. Without a window
            // none may come, so the request itself arrives as one: `done` yields once first.
            Queued::Quit => tasks.push(Task::done(()).then(|()| iced::exit())),
            Queued::Pane(command) => tasks.push(apply_pane(&mut state.panes, command, shared)),
            Queued::Action(window, request)
                if state.guide.as_ref().is_some_and(|g| g.id == window) =>
            {
                if state.guide.as_ref().is_some_and(|g| {
                    a11y::guide_press(&g.canvas, request.target_node, request.action)
                }) {
                    tasks.push(update(state, Message::ChangeKeys, shared));
                }
            }
            Queued::Action(window, request) if state.windows.contains_key(&window) => {
                let id = state.windows[&window];
                if let Some(slot) = state.slots.get(&id)
                    && slot.view.activate_requested_button(request)
                {
                    tasks.extend(apply(state, HudCommand::Destroy(id)));
                }
            }
            Queued::Action(window, request) if request.action == accesskit::Action::Focus => {
                if request.target_tree == accesskit::TreeId::ROOT
                    && state.guide.is_none()
                    && state.panes.modal_over(window).is_none()
                    && let Some(scene) = state.panes.scene_of(window)
                    && let Some(id) = a11y::focus_target(&scene.items, request.target_node).cloned()
                {
                    tasks.push(window::gain_focus(window).chain(scene.move_focus(window, id)));
                }
            }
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
        if let Some(task) = apply(state, HudCommand::Destroy(id)) {
            tasks.push(task);
        }
    }
    Task::batch(tasks)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::conformance::assert_next_card_accent;
