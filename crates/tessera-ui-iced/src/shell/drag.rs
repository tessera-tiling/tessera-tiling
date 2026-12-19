// SPDX-License-Identifier: GPL-3.0-or-later
//! A cycle row dragged in a pane window: grabbed, carried over the other rows, dropped or
//! cancelled.

use iced::window;
use tessera_ui::toolkit::id::NodeId;

use super::{Message, PaneEvent, Panes, Shared, State};
use crate::surface_draw::{Drag, RowDrag};

/// The pointer events a row drag follows: the primary button coming up, and the pointer leaving
/// the window.
pub(super) fn pointer(
    event: iced::Event,
    _status: iced::event::Status,
    window: window::Id,
) -> Option<Message> {
    match event {
        iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
            Some(Message::Released(window))
        }
        iced::Event::Mouse(iced::mouse::Event::CursorLeft) => Some(Message::Left(window)),
        _ => None,
    }
}

/// Follows `message` when it is a step of a row drag; whether it was one. Escape ends a drag in
/// progress and goes no further.
pub(super) fn route(state: &mut State, message: &Message, shared: &Shared) -> bool {
    match message {
        Message::Drag(window, step) => state.panes.drag(*window, step.clone()),
        Message::Left(window) => {
            state.panes.scene_of(*window).map(|scene| scene.drag.take());
        }
        Message::Released(window) => {
            if let Some((node, onto)) = state.panes.release(*window) {
                shared
                    .events
                    .lock()
                    .expect("events")
                    .push_back(PaneEvent::Drop { node, onto });
            }
        }
        Message::Escape => return state.panes.cancel_drag(),
        _ => return false,
    }
    true
}

impl Panes {
    /// Follows a step of a row drag in `window`: a grab starts it, and the row under the pointer
    /// is where it would land.
    pub(super) fn drag(&mut self, window: window::Id, step: Drag) {
        let Some(scene) = self.scene_of(window) else {
            return;
        };
        match step {
            Drag::Grab(node) => scene.drag = Some(RowDrag { node, over: None }),
            Drag::Over(row) => {
                if let Some(drag) = &mut scene.drag {
                    drag.over = Some(row);
                }
            }
            Drag::Out(row) => {
                if let Some(drag) = &mut scene.drag
                    && drag.over.as_ref() == Some(&row)
                {
                    drag.over = None;
                }
            }
        }
    }

    /// Ends the drag in `window`: the dragged row and the other row it was released over, if any.
    pub(super) fn release(&mut self, window: window::Id) -> Option<(NodeId, NodeId)> {
        let drag = self.scene_of(window)?.drag.take()?;
        let onto = drag.over.filter(|onto| *onto != drag.node)?;
        Some((drag.node, onto))
    }

    /// Ends every drag with no drop; whether one was in progress.
    pub(super) fn cancel_drag(&mut self) -> bool {
        self.scenes
            .values_mut()
            .filter_map(|scene| scene.drag.take())
            .count()
            > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::toolkit::id::Surface;

    /// A grabbed row released over another row reports the drop onto it; released over no
    /// row, or after Escape, it reports nothing. A repaint keeps the drag in progress.
    #[test]
    fn a_row_drag_drops_on_the_row_under_the_pointer_or_cancels() {
        let row = |name: &'static str| NodeId::root(Surface::Preferences).child(name);
        let mut panes = Panes::default();
        panes.show(1, None, iced::Size::new(1.0, 1.0), false, vec![]);
        let window = window::Id::unique();
        panes.opened(1, window);

        panes.drag(window, Drag::Grab(row("a")));
        panes.drag(window, Drag::Over(row("c")));
        panes.show(1, None, iced::Size::new(1.0, 1.0), false, vec![]);
        assert_eq!(panes.release(window), Some((row("a"), row("c"))));
        assert_eq!(panes.release(window), None, "the drag ended with the drop");

        panes.drag(window, Drag::Grab(row("a")));
        panes.drag(window, Drag::Out(row("a")));
        assert_eq!(panes.release(window), None, "released outside the list");

        panes.drag(window, Drag::Grab(row("a")));
        panes.drag(window, Drag::Over(row("b")));
        assert!(panes.cancel_drag(), "Escape ends the drag");
        assert_eq!(panes.release(window), None);
        assert!(!panes.cancel_drag(), "with no drag, Escape is the window's");

        panes.drag(window, Drag::Over(row("b")));
        assert_eq!(
            panes.release(window),
            None,
            "a pointer over a row starts no drag"
        );
    }
}
