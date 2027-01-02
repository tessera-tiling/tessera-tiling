// SPDX-License-Identifier: GPL-3.0-or-later
//! A request for a window that is open brings it to the reader, whatever hides it.

use iced::Vector;
use iced::advanced::widget::Id;
use iced::advanced::widget::operation::{Operation, Outcome, Scrollable};
use iced::widget::{operation, scrollable::AbsoluteOffset};

use super::*;

/// Where the reader was in a window. iced keeps it with the window and no scene holds it.
#[derive(Clone, Debug, Default)]
pub(super) struct Place {
    maximized: bool,
    /// How far each scroller is scrolled.
    scrolled: Vec<(Id, Vector)>,
}

impl Operation<Self> for Place {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Self>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _: iced::Rectangle,
        _: iced::Rectangle,
        offset: Vector,
        _: &mut dyn Scrollable,
    ) {
        self.scrolled.extend(id.map(|id| (id.clone(), offset)));
    }

    fn finish(&self) -> Outcome<Self> {
        Outcome::Some(self.clone())
    }
}

impl Panes {
    /// The open window of `key`, then the dialog that is open over it.
    fn stack(&self, key: u64) -> Vec<(u64, window::Id)> {
        let window = self.scenes.get(&key).and_then(|scene| scene.window);
        let dialog = window.and_then(|window| self.modal_over(window));
        let windows = window.into_iter().chain(dialog);
        windows
            .filter_map(|window| Some((*self.windows.get(&window)?, window)))
            .collect()
    }

    /// Restores the window of `key` and its dialog and gives them the focus. Where winit does not
    /// tell whether a window is minimized, it cannot restore one either: see [`reopen`].
    pub(super) fn raise(&self, key: u64) -> Task<Message> {
        let stack = self.stack(key);
        let Some(&(_, window)) = stack.first() else {
            return Task::none();
        };
        window::is_minimized(window).then(move |answer| match answer {
            None => iced::advanced::widget::operate(Place::default()).then(move |place: Place| {
                window::is_maximized(window).map(move |maximized| {
                    let scrolled = place.scrolled.clone();
                    Message::Reopen(
                        key,
                        window,
                        Place {
                            maximized,
                            scrolled,
                        },
                    )
                })
            }),
            Some(_) => stack.iter().fold(Task::none(), |task, (_, window)| {
                task.chain(window::minimize(*window, false))
                    .chain(window::gain_focus(*window))
            }),
        })
    }
}

/// Shows the scene of `asked` and that of its dialog in new windows, because iced cannot ask
/// Wayland to restore one. The reader who works in one of them has it in front already, and a
/// request about a `window` that was replaced since is done. The scene holds what the reader
/// typed; the rest of their `place` goes along.
pub(super) fn reopen(
    panes: &mut Panes,
    asked: u64,
    window: window::Id,
    place: Place,
    shared: &Arc<Shared>,
) -> Task<Message> {
    let stack = panes.stack(asked);
    if stack.first().is_none_or(|(_, open)| *open != window)
        || stack.iter().any(|(key, _)| panes.scenes[key].active)
    {
        return Task::none();
    }
    let front = stack
        .last()
        .and_then(|(key, _)| panes.scenes[key].focus.clone());
    // One after the other: the dialog must come on top, where nothing raises it later. An old
    // window closes after its new one exists, so the program is never without a window.
    let mut shown = Task::none();
    for (key, old) in stack {
        panes.windows.remove(&old);
        let maximized = place.maximized && key == asked;
        shown = shown
            .chain(pane::open(panes, key, maximized, shared))
            .chain(pane::close(old));
    }
    for (id, Vector { x, y }) in place.scrolled {
        shown = shown.chain(operation::scroll_to(id, AbsoluteOffset { x, y }));
    }
    if let Some(id) = front {
        shown = shown.chain(operation::focus(id.to_string()));
    }
    shown
}
