// SPDX-License-Identifier: GPL-3.0-or-later
//! The floating or workspace rule learned from a window.

use super::*;

impl App {
    /// Learns and persists a floating/workspace rule from `window`'s current state.
    pub(super) fn save_rule_for_window(&mut self, window: WindowId) {
        let Some(snapshot) = self.state.window(window).cloned() else {
            return;
        };
        let class = snapshot.observed.identity.class.trim().to_owned();
        if class.is_empty() {
            self.push_feedback(HudNotice::new(HudMessage::RuleNotSaved, &self.localizer));
            return;
        }
        let is_floating = snapshot.is_floating();
        let is_sticky =
            self.state.effective_membership(&snapshot) == tessera_core::WindowMembership::All;
        let float_placement = if is_floating {
            snapshot.observed.frame.and_then(|frame| {
                self.state
                    .output_work_area(snapshot.output())
                    .and_then(|work_area| {
                        tessera_core::rules::FloatPlacement::from_frame(frame, work_area)
                    })
            })
        } else {
            None
        };
        if is_floating || is_sticky {
            let mut bundle = tessera_settings::FloatingBundle::new(class.clone());
            bundle.sticky = is_sticky;
            bundle.float_placement = float_placement;
            if let Some(existing) = self
                .store
                .config
                .floating
                .iter_mut()
                .find(|entry| entry.bundle_id.eq_ignore_ascii_case(&class))
            {
                existing.sticky = is_sticky;
                existing.float_placement = float_placement;
                existing.enabled = true;
            } else {
                self.store.config.floating.push(bundle);
            }
        }
        if !is_sticky {
            let workspace = snapshot
                .observed
                .membership
                .workspace_or(self.state.workspace)
                .raw();
            let mut assignments = self.store.config.window_workspaces();
            if let Some(existing) = assignments
                .iter_mut()
                .find(|entry| entry.id.eq_ignore_ascii_case(&class))
            {
                existing.destination.workspace = tessera_core::rules::DestinationWorkspace::Named(
                    tessera_core::model::WorkspaceId::new(workspace),
                );
                existing.enabled = true;
            } else {
                assignments.push(tessera_core::rules::WorkspaceRule::new(class, workspace));
            }
            self.store.config.set_window_workspaces(&assignments);
        }
        let saved = self.save();
        if saved.is_ok()
            && let Some(app) = self.window_app_label(window)
        {
            self.push_feedback(HudNotice::new(
                HudMessage::RuleSaved { app: &app },
                &self.localizer,
            ));
        }
        self.report_failed_save(saved);
    }
}
