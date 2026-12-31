// SPDX-License-Identifier: GPL-3.0-or-later
//! Whether a window is minimized. iced reports no such event, so the loop asks the system in the
//! turns of a playing picture, and when the focus of a window changes, as it does when the system
//! hides or shows it. Wayland gives no answer, and there the window counts as shown.

use super::*;

impl Panes {
    /// Asks whether `window` is minimized. Only a change comes back as a message, so an answer
    /// starts no turn by itself.
    pub(super) fn ask_minimized(&self, window: window::Id) -> Task<Message> {
        let key = self.windows.get(&window);
        let Some(scene) = key.and_then(|key| self.scenes.get(key)) else {
            return Task::none();
        };
        let known = scene.minimized;
        window::is_minimized(window).then(move |answer| match answer {
            Some(minimized) if minimized != known => {
                Task::done(Message::Minimized(window, minimized))
            }
            _ => Task::none(),
        })
    }

    /// Asks for each window with a picture that waits for its next frame.
    pub(super) fn ask_playing(&self) -> impl Iterator<Item = Task<Message>> {
        let playing = self.scenes.values().filter(|scene| {
            scene.items.iter().any(|item| {
                matches!(&item.widget, surface_draw::Widget::Picture(picture) if picture.due().is_some())
            })
        });
        playing
            .filter_map(|scene| scene.window)
            .map(|window| self.ask_minimized(window))
    }
}
