// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::preferences::PreferencesWindowPolicy;
impl Panes {
    pub(super) fn moved(&mut self, window: window::Id, origin: iced::Point) {
        if let Some(scene) = self.scene_of(window) {
            scene.origin = Some(origin);
        }
    }

    pub(super) fn resized(&mut self, window: window::Id, size: iced::Size) {
        if let Some(scene) = self.scene_of(window) {
            scene.size = size;
        }
    }

    /// Drops every scene; the windows to close.
    pub(super) fn close_all(&mut self) -> Vec<window::Id> {
        for scene in self.scenes.values() {
            for item in &scene.items {
                if let surface_draw::Widget::Picture(picture) = &item.widget {
                    picture.cancel();
                }
            }
        }
        self.scenes.clear();
        self.windows.drain().map(|(window, _)| window).collect()
    }

    /// Where a new window of `key` opens: centred over its parent's last known frame, or
    /// `None` (the screen's centre) without a parent or while that frame is unknown.
    pub(super) fn origin_for(&self, key: u64) -> Option<iced::Point> {
        let scene = self.scenes.get(&key)?;
        let parent = scene.parent.and_then(|parent| self.scenes.get(&parent));
        let frame = parent.and_then(|parent| {
            parent.origin.map(|origin| {
                (
                    (origin.x, origin.y),
                    (parent.size.width, parent.size.height),
                )
            })
        });
        PreferencesWindowPolicy::dialog_origin(frame, (scene.size.width, scene.size.height))
            .map(|(x, y)| iced::Point::new(x, y))
    }

    /// The open dialog that takes the input of `window` away, if any.
    pub(super) fn modal_over(&self, window: window::Id) -> Option<window::Id> {
        let key = self.windows.get(&window)?;
        self.scenes
            .values()
            .filter(|scene| scene.parent == Some(*key))
            .find_map(|scene| scene.window)
    }
}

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
            // The next turn prepares the pictures of the scene.
            shared.waker.wake();
            // A repaint never resizes the window: the reader owns its size, and a stale size
            // here fights the reader's drag.
            if let Some(window) = existing {
                a11y::adapter::update(window, panes.scenes[&key].tree());
                return Task::none();
            }
            open(panes, key, false, shared)
        }
        PaneCommand::Raise(key) => panes.raise(key),
        PaneCommand::Focus(key, id) => {
            let Some(window) = panes.scenes.get(&key).and_then(|scene| scene.window) else {
                return Task::none();
            };
            if panes.modal_over(window).is_some() {
                return Task::none();
            }
            let Some(scene) = panes.scenes.get_mut(&key) else {
                return Task::none();
            };
            if !scene
                .items
                .iter()
                .any(|item| item.id == id && a11y::focusable(item))
            {
                return Task::none();
            }
            scene.menu = None;
            scene.focus = Some(id.clone());
            a11y::adapter::update(window, scene.tree());
            iced::widget::operation::focus(id.to_string())
        }
        PaneCommand::Copy(text) => iced::clipboard::write(text),
        PaneCommand::Close(key) => panes.close(key).map_or_else(Task::none, close),
        PaneCommand::CloseAll => Task::batch(panes.close_all().into_iter().map(close)),
    }
}

/// Opens a window for the scene of `key`.
pub(super) fn open(
    panes: &mut Panes,
    key: u64,
    maximized: bool,
    shared: &Arc<Shared>,
) -> Task<Message> {
    let scene = &panes.scenes[&key];
    let (size, tree) = (scene.size, scene.tree());
    let position = panes
        .origin_for(key)
        .map_or(window::Position::Centered, window::Position::Specific);
    // Hidden until the accessibility adapter is attached: the Windows adapter refuses a
    // window that was ever visible, the macOS one a view anything observed.
    let (window, task) = window::open(window::Settings {
        size,
        position,
        maximized,
        visible: false,
        ..window::Settings::default()
    });
    panes.opened(key, window);
    a11y::adapter::expect(window, tree);
    let shared = Arc::clone(shared);
    task.then(move |window| {
        a11y::adapter::attach(window, Arc::clone(&shared))
            .then(move |_| window::set_mode(window, window::Mode::Windowed))
            // Where it landed, for a dialog that opens over it later.
            .chain(
                window::position(window).map(move |origin| {
                    origin.map_or(Message::Sink, |at| Message::Moved(window, at))
                }),
            )
    })
}

/// Closes a pane window, its accessibility adapter first.
pub(super) fn close(window: window::Id) -> Task<Message> {
    a11y::adapter::detach(window);
    window::close(window)
}
