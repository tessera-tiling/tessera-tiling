// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

impl Panes {
    #[cfg(test)]
    pub(crate) fn test_show(&mut self, size: iced::Size, dark: bool, items: Vec<Item>) {
        self.show(0, None, size, dark, items);
        if self.scenes[&0].window.is_none() {
            self.opened(0, window::Id::unique());
        }
    }

    #[cfg(test)]
    pub(crate) fn test_items(&self) -> &[Item] {
        &self.scenes[&0].items
    }

    #[cfg(test)]
    pub(crate) fn test_shift(&mut self, pixels: u32) {
        for item in &mut self.scenes.get_mut(&0).unwrap().items {
            item.frame.0 += pixels;
        }
    }

    #[cfg(test)]
    pub(crate) fn test_close(&mut self) {
        self.close(0);
    }

    /// Stores the scene; the key's open window, if it has one (a repaint reuses it, with the
    /// frame it reported).
    pub(super) fn show(
        &mut self,
        key: u64,
        parent: Option<u64>,
        size: iced::Size,
        dark: bool,
        mut items: Vec<Item>,
    ) -> Option<window::Id> {
        let open = self.scenes.get(&key).filter(|scene| scene.window.is_some());
        if let Some(previous) = open {
            let pictures: HashMap<_, _> = previous
                .items
                .iter()
                .filter_map(|item| match &item.widget {
                    surface_draw::Widget::Picture(picture) => Some((&item.id, picture)),
                    _ => None,
                })
                .collect();
            for item in &mut items {
                if let surface_draw::Widget::Picture(picture) = &mut item.widget
                    && let Some(previous) = pictures.get(&item.id)
                {
                    picture.reuse(previous);
                }
            }
        }
        if let Some(previous) = self.scenes.get(&key) {
            for old in &previous.items {
                if let surface_draw::Widget::Picture(picture) = &old.widget
                    && !items.iter().any(|item| matches!(&item.widget, surface_draw::Widget::Picture(next) if picture.shares_work_with(next)))
                {
                    picture.cancel();
                }
            }
        }
        let window = open.and_then(|scene| scene.window);
        let origin = open.and_then(|scene| scene.origin);
        let drag = open.and_then(|scene| scene.drag.clone());
        let typed = open.and_then(|scene| scene.typed.clone());
        let size = open.map_or(size, |scene| scene.size);
        let scale = open.and_then(|scene| scene.scale);
        let minimized = open.is_some_and(|scene| scene.minimized);
        let active = open.is_some_and(|scene| scene.active);
        self.scenes.insert(
            key,
            Scene {
                menu: None,
                focus: focus::initial(&items, open.and_then(|scene| scene.focus.as_ref())),
                by_key: open.is_some_and(|scene| scene.by_key),
                dark,
                items,
                window,
                parent,
                size,
                scale,
                minimized,
                active,
                origin,
                drag,
                typed: None,
            },
        );
        self.keep_typed(key, typed);
        window
    }

    pub(super) fn scene_of(&mut self, window: window::Id) -> Option<&mut Scene> {
        let key = self.windows.get(&window)?;
        self.scenes.get_mut(key)
    }

    /// Each picture of the open windows: the scheme and the scale of its window, whether that is
    /// minimized, its size, and its player.
    pub(super) fn pictures(
        &self,
    ) -> impl Iterator<Item = (bool, f32, bool, (u32, u32), &crate::picture::Picture)> {
        let open = self.scenes.values().filter(|scene| scene.window.is_some());
        let open = open.filter_map(|scene| Some((scene, scene.scale?)));
        open.flat_map(|(scene, scale)| {
            scene.items.iter().filter_map(move |item| {
                let surface_draw::Widget::Picture(picture) = &item.widget else {
                    return None;
                };
                let (_, _, width, height) = item.frame;
                let size = (width, height);
                Some((scene.dark, scale, scene.minimized, size, &**picture))
            })
        })
    }

    pub(super) fn opened(&mut self, key: u64, window: window::Id) {
        if let Some(scene) = self.scenes.get_mut(&key) {
            scene.window = Some(window);
            scene.minimized = false;
            scene.active = false;
            self.windows.insert(window, key);
        }
    }

    /// Drops the key's scene; the window to close, if one was open.
    pub(super) fn close(&mut self, key: u64) -> Option<window::Id> {
        let scene = self.scenes.remove(&key)?;
        for item in &scene.items {
            if let surface_draw::Widget::Picture(picture) = &item.widget {
                picture.cancel();
            }
        }
        let window = scene.window?;
        self.windows.remove(&window);
        Some(window)
    }
}
