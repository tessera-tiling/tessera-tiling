// SPDX-License-Identifier: GPL-3.0-or-later
//! A request for a window that is open brings it to the reader, whatever hides it.

use super::*;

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

    /// Restores the window of `key` and its dialog and gives them the focus. A system that does
    /// not tell whether a window is minimized does not restore one either: see [`reopen`].
    pub(super) fn raise(&self, key: u64) -> Task<Message> {
        let stack = self.stack(key);
        let Some(&(_, window)) = stack.first() else {
            return Task::none();
        };
        window::is_minimized(window).then(move |answer| match answer {
            None => Task::done(Message::Reopen(key)),
            Some(_) => stack.iter().fold(Task::none(), |task, (_, window)| {
                task.chain(window::minimize(*window, false))
                    .chain(window::gain_focus(*window))
            }),
        })
    }
}

/// Shows the scene of `key` and that of its dialog in new windows, because Wayland lets no window
/// come back by itself. The reader who works in one of them has it in front already.
pub(super) fn reopen(panes: &mut Panes, key: u64, shared: &Arc<Shared>) -> Task<Message> {
    let stack = panes.stack(key);
    if stack.iter().any(|(key, _)| panes.scenes[key].active) {
        return Task::none();
    }
    let reopened = stack.into_iter().flat_map(|(key, old)| {
        panes.windows.remove(&old);
        [pane::open(panes, key, shared), pane::close(old)]
    });
    Task::batch(reopened.collect::<Vec<_>>())
}
