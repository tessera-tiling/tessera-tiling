// SPDX-License-Identifier: GPL-3.0-or-later
//! Own the panel for exactly the lifetime of its poll loop.
use super::{Panel, PanelEvent, PanelSurface};
use crate::hud::NativeWindow;
#[derive(Default)]
pub struct Controller {
    surface: Option<Box<dyn PanelSurface>>,
    last: Option<Panel>,
    held: super::Held,
    /// The window `place` was last asked to move, at its size.
    placed: Option<NativeWindow>,
}
impl Controller {
    /// `place` answers what moves the window of a panel its toolkit cannot place. It is asked
    /// before the panel is on the screen, while the active window is still the person's.
    pub fn update(
        &mut self,
        requested: bool,
        create: impl FnOnce() -> Option<Box<dyn PanelSurface>>,
        model: impl FnOnce() -> Panel,
        place: impl FnOnce(NativeWindow) -> Box<dyn FnOnce()>,
    ) -> Option<PanelEvent> {
        if !requested {
            self.close();
            return None;
        }
        if self.surface.is_none() {
            self.surface = create();
        }
        let surface = self.surface.as_mut()?;
        match surface.event() {
            Some(PanelEvent::Held(keys)) => self.held = keys,
            Some(event) => {
                self.close();
                return Some(event);
            }
            None => {}
        }
        let mut panel = model();
        panel.held = self.held;
        if let Some(accent) = surface.accent() {
            panel.paint_with(accent);
        }
        if self.last.as_ref() != Some(&panel) {
            surface.show(&panel);
            // Only a new size moves the panel: a held key repaints it where the person left it.
            let window = surface.placement().window();
            if self.placed != window
                && let Some(window) = window
            {
                surface.after_map(place(window));
            }
            self.placed = window;
            self.last = Some(panel);
        }
        None
    }
    fn close(&mut self) {
        if let Some(mut surface) = self.surface.take() {
            surface.close();
        }
        self.last = None;
        self.placed = None;
        self.held = super::Held::default();
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        self.close();
    }
}
