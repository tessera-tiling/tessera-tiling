// SPDX-License-Identifier: GPL-3.0-or-later
//! The saved choice between one layout for every monitor and one layout for each of them.

use std::collections::BTreeSet;

use super::*;
use tessera_core::apply_command;

impl App {
    /// The arrangement `independent-layouts-per-output` names. Absent, or in a
    /// configuration whose preferences cannot be decoded, every output shares one layout.
    pub(super) fn saved_arrangement(&self) -> ArrangementMode {
        let independent = self
            .store
            .config
            .preferences()
            .is_ok_and(|preferences| preferences.independent_layouts_per_output);
        if independent {
            ArrangementMode::IndependentPerOutput
        } else {
            ArrangementMode::Shared
        }
    }

    /// Puts the session in the saved arrangement. The frames are left to the relayout that
    /// ends the projection, which also reports a layout that does not fit.
    pub(super) fn follow_saved_arrangement(&mut self, apply_active: bool) -> Result<(), AppError> {
        let before = self.state.policy.arrangement;
        let saved = self.saved_arrangement();
        match apply_command(&mut self.state, Command::SelectArrangement(saved)) {
            Ok(_) | Err(CoreError::Layout(_)) => {}
            Err(error) => return Err(AppError::command(&error)),
        }
        if !apply_active && before != saved && saved == ArrangementMode::IndependentPerOutput {
            self.seed_layouts_from_config(false, None, Some(&self.connected_monitors()))?;
            self.persist_workspace_layout(self.state.workspace);
            return Ok(());
        }
        self.restore_monitors_after(before)
    }

    /// Restores the entries of the monitors when the arrangement in force has just started to
    /// give each monitor its own layout: a shared arrangement refuses them. In both directions the
    /// monitors of the active profile keep its layout.
    pub(super) fn restore_monitors_after(
        &mut self,
        before: ArrangementMode,
    ) -> Result<(), AppError> {
        if before == self.state.policy.arrangement {
            return Ok(());
        }
        if before != ArrangementMode::Shared {
            return self.show_profile_layouts();
        }
        // Reading the entries again does not end what the user chose over the profile.
        let chosen = self.state.chosen_over_profile();
        self.restore_output_layouts();
        self.seed_layouts_from_config(true, None, Some(&self.connected_monitors()))?;
        self.state.keep_over_profile(&chosen);
        self.show_profile_layouts()
    }

    /// Writes the arrangement in force to the configuration.
    pub(super) fn persist_arrangement(&mut self) {
        if self.store.config.preferences().is_err() {
            return;
        }
        let independent = self.state.policy.arrangement == ArrangementMode::IndependentPerOutput;
        let saved = self
            .store
            .edit_prefs(|prefs| prefs.independent_layouts_per_output = independent)
            .and_then(|()| self.save());
        self.report_failed_save(saved);
    }

    fn connected_monitors(&self) -> BTreeSet<OutputId> {
        self.translator.output_keys().keys().copied().collect()
    }
}
