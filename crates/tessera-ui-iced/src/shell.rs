// SPDX-License-Identifier: GPL-3.0-or-later
//! The iced daemon loop: hosts the HUD windows and pumps the timer/wake scheduler.
//!
//! [`run`] blocks the calling (main) thread like every provider's event loop.
//! Poller threads talk to it through [`Shared`]: what they post lands on a queue and wakes the
//! loop, which drains it in one turn (`Message::Tick`). Between two turns it sleeps, with a
//! timer armed only for work that is due.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::window;
use iced::{Element, Task};

use tessera_core::geometry::Rect;
use tessera_ui::hud::HudCard;
use tessera_ui::preferences::OrderArrow;
use tessera_ui::toolkit::component::{Level, Miniature};

use crate::a11y;
use crate::hud_draw;
use crate::platform;
use crate::surface_draw::{self, Drag, Item, Msg, Report, RowDrag};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::recorder::RawKeyStroke;

use tessera_ui::application::ICED_PANE_TITLE as PANE_TITLE;

mod comparison;
pub(crate) use comparison::{HudComparison, SwapSource};
#[cfg(test)]
pub(crate) use comparison::{PINNED_PICTURE, pinned_picture};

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
    pub(crate) sign_picture: Option<surface_draw::NeutralSymbol>,
    pub(crate) scale: f32,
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
    /// Brings the window of this key to the reader, with its dialog; nothing when it is not open.
    Raise(u64),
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
    Order(window::Id, OrderArrow),
    Focused(window::Id),
    CheckEntry(window::Id, bool),
    EntryFocus(window::Id, Option<NodeId>),
    Held(iced::keyboard::Modifiers),
    ChangeKeys,
    Blur(window::Id),
    Rescaled(window::Id, f32),
    /// The system minimized the window, or restored it.
    Minimized(window::Id, bool),
    /// iced cannot restore this window of the pane key: its scene is shown in a new one.
    Reopen(u64, window::Id, raise::Place),
    /// The window has drawn a picture that waited for it.
    Redrawn(window::Id),
    /// A turn of the loop: something was posted, or the armed timer went off.
    Tick,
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
mod minimized;
#[cfg(test)]
pub(crate) use focus::next_focus;
pub(crate) mod guide;
mod pane;
mod panes;
mod raise;
mod redraws;
mod shared;
mod stepper;
mod turns;
mod view;
mod welcome;
use card_window::{Slot, apply, shape};
use events::{subscription, undo_target};
use pane::apply_pane;
pub(crate) use shared::{Shared, register_wake};
pub(crate) use turns::{LoopWaker, turns};
use view::{view, window_theme};

#[derive(Default)]
struct State {
    guide: Option<guide::GuideWindow>,
    slots: HashMap<u64, Slot>,
    windows: HashMap<window::Id, u64>,
    panes: Panes,
    /// The newest HUD window got its platform dress; a window the system had not named yet
    /// when it opened is dressed in a later turn.
    dressed: bool,
}

/// The painted windows: one per caller key, so a repaint never leaks a second window.
#[derive(Default)]
pub(crate) struct Panes {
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
    scale: Option<f32>,
    /// The system last answered that the window is minimized; a repaint keeps it.
    minimized: bool,
    /// The window has the focus of the system; a repaint keeps it.
    active: bool,
    /// Where the window last reported it stands; unknown until it does.
    origin: Option<iced::Point>,
    /// The cycle row being dragged; a repaint keeps it.
    drag: Option<RowDrag>,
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
    .subscription(move |state: &State| subscription(state, &shared));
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
            && slot.scale != scale
        {
            slot.scale = scale;
            slot.regenerate();
        }
        if let Some(scene) = state.panes.scene_of(id) {
            scene.scale = Some(scale);
            shared.waker.wake();
        }
        return Task::none();
    }
    if let Message::Minimized(window, minimized) = message {
        if let Some(scene) = state.panes.scene_of(window) {
            scene.minimized = minimized;
            shared.waker.wake();
        }
        return Task::none();
    }
    if let Message::Reopen(key, window, place) = message {
        return raise::reopen(&mut state.panes, key, window, place, shared);
    }
    if let Message::Redrawn(window) = message {
        if let Some(scene) = state.panes.scene_of(window) {
            scene.pictures().for_each(crate::picture::Picture::drawn);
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
    if let Message::Focused(window) | Message::Blur(window) = message
        && let Some(scene) = state.panes.scene_of(window)
    {
        scene.active = matches!(message, Message::Focused(_));
    }
    if let Message::Focused(window) = message {
        if let Some(guide) = state.guide.as_mut().filter(|guide| guide.id == window) {
            guide.received_focus = true;
        }
        a11y::adapter::window_focus(window, true);
        return state.panes.ask_minimized(window);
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
    if let Message::Order(window, arrow) = message {
        if state.guide.is_none()
            && state.panes.modal_over(window).is_none()
            && let Some(scene) = state.panes.scene_of(window)
            && let Some(node) = scene.focus.clone()
        {
            shared.report(PaneEvent::Order { node, arrow });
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
            shared.report(PaneEvent::Closed(key));
        }
        return Task::none();
    }
    if let Message::Resized(window, size) = message {
        if let Some(key) = state.panes.windows.get(&window) {
            let event = PaneEvent::Resized(*key, size.width as u32, size.height as u32);
            shared.report(event);
            state.panes.resized(window, size);
            return state.panes.ask_minimized(window);
        }
        // A resize can drop what the dress set, so it is applied again.
        card_window::dress(state);
        return shape(state, window);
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
        shared.report(event);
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
        if state.panes.windows.contains_key(&window) {
            return window::scale_factor(window).map(move |scale| Message::Rescaled(window, scale));
        }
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
    if let Message::Blur(window) = message {
        tasks.push(state.panes.ask_minimized(window));
    }
    let mut batch = shared.take_queue();
    if matches!(message, Message::Tick) {
        tasks.extend(state.panes.ask_playing());
        for (dark, scale, minimized, (width, height), picture) in state.panes.pictures() {
            picture.occlude(minimized);
            picture.prepare(dark, width, height, scale, &shared.waker);
        }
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
