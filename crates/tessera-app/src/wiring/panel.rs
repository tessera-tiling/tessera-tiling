// SPDX-License-Identifier: GPL-3.0-or-later
//! Shortcut guide and the durable first-arrangement invitation.
use super::{App, ProcessRequest, preferences_model, tray};
use tessera_ui::preferences::welcome;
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
            tessera_ui::accent::raw_accent_in_force(true)
                .unwrap_or_else(|| tessera_ui::toolkit::names::Color::Accent.srgb(true)),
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
        consume(&path, true, true).then(|| {
            let mut notice = self.welcome_notice(true);
            for reason in self.welcome_failures.drain(..) {
                notice = notice.with_line(&reason);
            }
            notice
        })
    }

    pub(super) fn welcome_notice(&self, arranged: bool) -> HudNotice {
        use tessera_i18n::ids::*;
        use tessera_ui::{hud::NoticeAction, toolkit::component::TextRef, tray::TrayAction};
        let model = preferences_model(self);
        let id = if arranged {
            tessera_core::actions::ids::SHOW_SHORTCUTS
        } else {
            tessera_core::actions::ids::TOGGLE_TILING
        };
        let usable = self
            .shortcuts
            .registration
            .as_ref()
            .is_some_and(|list| !list.iter().any(|c| c.binding.action.as_str() == id));
        let key = if usable {
            welcome::key(&model, id)
        } else {
            String::new()
        };
        let l = &self.localizer;
        let (message, label, action) = if arranged {
            (
                HudMessage::FirstArrangement { key: &key },
                UI_COMMAND_RESTORE_WINDOW_POSITIONS,
                TrayAction::RestoreWindowPositions,
            )
        } else {
            (
                HudMessage::TilingLeftOff,
                UI_TRAY_ORGANIZE,
                TrayAction::ToggleTiling,
            )
        };
        let mut notice = HudNotice::new(message, l);
        if !arranged
            && (!self.missing_tiling_operations().is_empty()
                || self.state.validity.resync_required())
        {
            if let Some(reason) = model.debug.integration_reason() {
                notice = notice.with_line(&l.text(reason));
            } else if self.accessibility_withheld() {
                notice = notice.with_line(&l.text(UI_WELCOME_MISSING));
            }
            return notice.with_actions(
                NoticeAction {
                    label: TextRef::new(UI_WELCOME_OPEN),
                    action: TrayAction::OpenWelcome,
                },
                None,
                l,
            );
        }
        if !key.is_empty() {
            if arranged {
                notice = notice.with_line(&format!("{}   {key}", l.text(UI_WELCOME_ALL)));
            } else {
                notice = notice.with_line(&key);
            }
        }
        if self.tray_availability.is_available() && !model.general.hide_menu_bar_icon {
            let place = if self.platform == Some(tessera_ui::Platform::MacOs) {
                UI_WELCOME_MENU
            } else {
                UI_WELCOME_TRAY
            };
            notice.with_line(&format!("{} → {}", l.text(place), l.text(label)))
        } else {
            notice.with_actions(
                NoticeAction {
                    label: TextRef::new(label),
                    action,
                },
                None,
                l,
            )
        }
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
