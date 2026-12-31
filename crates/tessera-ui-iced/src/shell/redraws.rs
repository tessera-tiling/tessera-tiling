// SPDX-License-Identifier: GPL-3.0-or-later
//! The pace of the pictures. The system may hold back the redraw of a window that nobody sees, as
//! Wayland does. The next frame of a picture is asked for after the redraw that drew the last one,
//! so a hidden window prepares none.

use super::*;
use crate::picture::Picture;
use iced::Subscription;

impl Scene {
    pub(super) fn pictures(&self) -> impl Iterator<Item = &Picture> {
        self.items.iter().filter_map(|item| match &item.widget {
            surface_draw::Widget::Picture(picture) => Some(&**picture),
            _ => None,
        })
    }
}

impl Panes {
    /// The redraws that a picture waits for, and no other: iced redraws every window after a
    /// message, so a message for each redraw would never end.
    pub(super) fn redraws(&self) -> Subscription<Message> {
        let waiting = self
            .scenes
            .values()
            .filter(|scene| scene.pictures().any(Picture::waits_for_redraw));
        Subscription::batch(waiting.filter_map(|scene| scene.window).map(|window| {
            iced::event::listen_raw(redrawn)
                .with(window)
                .filter_map(|(waiting, redrawn)| {
                    (redrawn == waiting).then_some(Message::Redrawn(redrawn))
                })
        }))
    }
}

fn redrawn(event: iced::Event, _: iced::event::Status, window: window::Id) -> Option<window::Id> {
    matches!(
        event,
        iced::Event::Window(window::Event::RedrawRequested(_))
    )
    .then_some(window)
}
