// SPDX-License-Identifier: GPL-3.0-or-later
//! Shortcut guide and the durable first-arrangement invitation.
use super::{App, ProcessRequest, preferences_model, tray};
use tessera_ui::preferences::{ModifierNames, pages::shortcuts::keycap_titles_on};
use tessera_ui::{
    hud::{HudMessage, HudNotice},
    panel::Panel,
};
pub(super) const MARKER: &str = "first-arrangement-notice";

fn consume(path: &std::path::Path, ready: bool, usable: bool) -> bool {
    ready && std::fs::remove_file(path).is_ok() && usable
}

impl App {
    pub fn panel_requested(&self) -> bool {
        self.process_requests
            .contains(&ProcessRequest::ShowShortcuts)
    }
    pub(crate) fn close_panel(&mut self) {
        if self.process_requests.remove(&ProcessRequest::ShowShortcuts) {
            // Native dismissal and the next active-client event are asynchronous.
            self.shortcuts.returning_focus = self
                .state
                .active_window()
                .map(|id| (id, self.clock.now() + std::time::Duration::from_millis(500)));
        }
    }
    pub(super) fn guide_focus(
        &mut self,
        observed: Option<super::WindowId>,
    ) -> Option<super::WindowId> {
        if observed.is_some() || self.panel_requested() {
            self.shortcuts.returning_focus = None;
            return observed.or_else(|| self.state.active_window());
        }
        let (former, until) = self.shortcuts.returning_focus?;
        if self.clock.now() >= until || self.state.active_window() != Some(former) {
            self.shortcuts.returning_focus = None;
            return None;
        }
        Some(former)
    }
    pub(crate) fn panel_model(&self) -> Panel {
        let model = preferences_model(self);
        Panel::build(
            &model,
            &self.localizer,
            self.state.outputs.len(),
            model.workspace_layout_rows.len(),
            tray::displayed_layout(self).key(),
            tessera_ui::accent::accent_in_force(true).unwrap_or([53, 132, 228]),
        )
    }
    pub(super) fn first_arrangement(&mut self) -> Option<HudNotice> {
        if self.shortcuts.notice_decided
            || self.shortcuts.pending
            || self.accessibility_withheld()
            || !self.state.policy.tiling_enabled
            || self.state.presentation_mode
            || self.state.validity.resync_required()
            || self.state.tiled_window_count() == 0
        {
            return None;
        }
        self.shortcuts.notice_decided = true;
        let path = self.store.path().with_file_name(MARKER);
        let id = tessera_core::actions::ids::SHOW_SHORTCUTS;
        let usable = self
            .shortcuts
            .registration
            .as_ref()
            .is_some_and(|list| !list.iter().any(|c| c.binding.action.as_str() == id));
        if !consume(&path, true, usable) {
            return None;
        }
        let model = preferences_model(self);
        let acc = model
            .shortcuts
            .command_accelerators
            .get(id)
            .filter(|a| !a.is_empty())?;
        let names = model.general.terms.modifier_names;
        let key =
            keycap_titles_on(names, acc, &self.localizer).join(if names == ModifierNames::Glyphs {
                ""
            } else {
                "+"
            });
        if key.is_empty() {
            return None;
        }
        Some(HudNotice::new(
            HudMessage::FirstArrangement { key: &key },
            &self.localizer,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_arrangement_waits_and_consumes_even_when_the_key_failed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(MARKER);
        for usable in [false, true] {
            std::fs::write(&path, []).unwrap();
            assert!(!consume(&path, false, usable));
            assert!(path.exists());
            assert_eq!(consume(&path, true, usable), usable);
            assert!(!path.exists());
            assert!(!consume(&path, true, usable));
        }
    }
}
