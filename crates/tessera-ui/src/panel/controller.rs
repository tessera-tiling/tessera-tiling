// SPDX-License-Identifier: GPL-3.0-or-later
//! Own the panel for exactly the lifetime of its poll loop.
use super::{Panel, PanelEvent, PanelSurface};
#[derive(Default)]
pub struct Controller {
    surface: Option<Box<dyn PanelSurface>>,
    last: Option<Panel>,
    held: super::Held,
}
impl Controller {
    pub fn update(
        &mut self,
        requested: bool,
        create: impl FnOnce() -> Option<Box<dyn PanelSurface>>,
        model: impl FnOnce() -> Panel,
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
            self.last = Some(panel);
        }
        None
    }
    fn close(&mut self) {
        if let Some(mut surface) = self.surface.take() {
            surface.close();
        }
        self.last = None;
        self.held = super::Held::default();
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        self.close();
    }
}
