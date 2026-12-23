// SPDX-License-Identifier: GPL-3.0-or-later
//! A focusable guide in the existing iced daemon.
use crate::shell::Shared;
use std::sync::Arc;
use tessera_core::geometry::Rect;
use tessera_ui::panel::{Panel, PanelEvent, PanelSurface};
pub struct Guide(Arc<Shared>, Option<Rect>);
impl Guide {
    pub fn new(shared: Arc<Shared>) -> Self {
        // An event that came after the last panel had gone is not one of this panel.
        *shared.guide_event.lock().unwrap() = None;
        Self(shared, None)
    }
}
impl PanelSurface for Guide {
    fn place_within(&mut self, area: Rect) {
        self.1 = Some(area);
    }
    fn show(&mut self, panel: &Panel) {
        self.0.guide(Some((panel.clone(), self.1)));
    }
    fn close(&mut self) {
        self.0.guide(None);
    }
    fn event(&mut self) -> Option<PanelEvent> {
        self.0.guide_event.lock().unwrap().take()
    }
}
