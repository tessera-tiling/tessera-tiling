// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
pub(super) fn apply_pane(
    panes: &mut Panes,
    command: PaneCommand,
    shared: &Arc<Shared>,
) -> Task<Message> {
    match command {
        PaneCommand::Show {
            key,
            parent,
            size,
            dark,
            items,
        } => {
            let size = iced::Size::new(size.0 as f32, size.1 as f32);
            let existing = panes.show(key, parent, size, dark, items);
            let tree = panes.scenes[&key].tree();
            // A repaint never resizes the window: the reader owns its size, and a stale size
            // here fights the reader's drag.
            if let Some(window) = existing {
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
            a11y::adapter::expect(window, tree);
            let shared = Arc::clone(shared);
            task.then(move |window| {
                let shared = Arc::clone(&shared);
                window::run(window, move |handle| {
                    a11y::adapter::attach(handle, window, shared);
                })
                .then(move |()| window::set_mode(window, window::Mode::Windowed))
                // Where it landed, for a dialog that opens over it later.
                .chain(window::position(window).map(move |origin| {
                    origin.map_or(Message::Sink, |at| Message::Moved(window, at))
                }))
            })
        }
        PaneCommand::Focus(key, id) => {
            if let Some(window) = panes.scenes.get(&key).and_then(|scene| scene.window)
                && panes.modal_over(window).is_none()
                && let Some(scene) = panes.scene_of(window)
                && scene
                    .items
                    .iter()
                    .any(|item| item.id == id && a11y::focusable(item))
            {
                return scene.move_focus(window, id);
            }
            Task::none()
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
