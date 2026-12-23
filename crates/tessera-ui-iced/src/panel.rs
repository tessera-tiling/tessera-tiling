// SPDX-License-Identifier: GPL-3.0-or-later
//! A focusable guide in the existing iced daemon.
use crate::shell::Shared;
use std::sync::Arc;
use tessera_ui::panel::{Panel, PanelEvent, PanelSurface};
pub struct Guide(Arc<Shared>);
impl Guide {
    pub fn new(shared: Arc<Shared>) -> Self {
        Self(shared)
    }
}
impl PanelSurface for Guide {
    fn show(&mut self, panel: &Panel) {
        self.0.guide(Some(panel.clone()));
    }
    fn close(&mut self) {
        self.0.guide(None);
    }
    fn event(&mut self) -> Option<PanelEvent> {
        self.0.guide_event.lock().unwrap().take()
    }
}
