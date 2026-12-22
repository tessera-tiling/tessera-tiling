// SPDX-License-Identifier: GPL-3.0-or-later
//! The saved layouts of workspaces that appear while the session runs.

use super::*;
use tessera_core::observed::Workspace;

impl App {
    /// Restores what the file holds for workspaces the session sees for the first time after its
    /// start. It runs before the observation that names them, so a workspace that is already the
    /// active one shows its own layout instead of the one the session comes from. A workspace
    /// that returns still has its slots or its areas, and keeps them.
    pub(super) fn restore_late_workspaces(
        &mut self,
        observed: &[Workspace],
    ) -> Result<(), AppError> {
        // The first inventory is the start: the projection of the configuration restores it.
        if self.state.workspace_count().is_none() {
            return Ok(());
        }
        let mut seen = self.known_workspaces();
        seen.extend(
            self.state
                .layouts()
                .keys()
                .filter_map(|slot| slot.workspace),
        );
        seen.extend(self.state.areas.keys().map(|(workspace, _)| *workspace));
        let late: BTreeSet<_> = observed
            .iter()
            .map(|workspace| workspace.id)
            .filter(|workspace| !seen.contains(workspace))
            .collect();
        if late.is_empty() {
            return Ok(());
        }
        self.seed_layouts_from_config(true, Some(&late), None)
    }

    pub(super) fn known_workspaces(&self) -> BTreeSet<CoreWorkspaceId> {
        let known = self.state.workspaces.iter();
        known.map(|workspace| workspace.id).collect()
    }
}
