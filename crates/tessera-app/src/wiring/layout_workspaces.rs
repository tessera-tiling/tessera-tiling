// SPDX-License-Identifier: GPL-3.0-or-later
//! The saved layouts of workspaces that appear, or change their number, while the session runs.

use std::collections::BTreeMap;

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
        self.seed_layouts_from_config(true, Some(&late), None)?;
        self.show_profile_layouts()
    }

    /// Gives each workspace of `moved` its layouts under its new number, in the session and in
    /// the file. A desktop that removes a workspace gives its number to the next one.
    pub(super) fn follow_renumbered_workspaces(
        &mut self,
        moved: &BTreeMap<CoreWorkspaceId, CoreWorkspaceId>,
    ) {
        if moved.is_empty() {
            return;
        }
        let first = self.known_workspaces().first().map_or(0, |it| it.raw());
        let numbers = moved.iter().map(|(old, new)| (old.raw(), new.raw()));
        let config = &mut self.store.config;
        let stored = config.renumber_workspaces(&numbers.collect(), first);
        self.state.renumber_workspaces(moved);
        self.monitors.renumber_workspaces(moved);
        if self.topology_profiles.renumber_workspaces(moved) {
            self.persist_topology_profiles();
        }
        if stored {
            // A monitor that showed the shared layout of the removed workspace has its own now.
            self.persist_workspace_layouts();
            self.schedule_save();
        }
    }

    /// Writes which connected monitors show the same windows on every workspace, for the time when
    /// one of them is unplugged.
    pub(super) fn remember_spanning_monitors(&mut self) {
        let keys = self.translator.output_keys().iter();
        // A name of two equal monitors follows the first one.
        let seen = keys
            .rev()
            .flat_map(|(output, key)| {
                let spans = self.state.spans_workspaces(*output);
                let names = key.names.iter();
                names.map(move |name| (name.as_str(), spans))
            })
            .collect();
        if self.store.config.remember_spanning_outputs(&seen) {
            self.schedule_save();
        }
    }

    /// Gives a backend that names its desktops the numbers the file holds for them. A new desktop
    /// gets a number under which nothing is stored.
    pub(super) fn restore_workspace_numbers(&mut self) {
        let numbers = self.store.config.desktop_numbers();
        let used = numbers.values().copied().max();
        let used = used.max(self.store.config.stored_workspaces().last().copied());
        let next = used.map_or(CoreWorkspaceId::FIRST, |last| {
            CoreWorkspaceId::new(last.saturating_add(1))
        });
        let known = numbers
            .into_iter()
            .map(|(key, number)| (key, CoreWorkspaceId::new(number)))
            .collect();
        self.translator.numbers_from_file = self.backend.restore_workspace_ids(&known, next);
    }

    /// Writes the number of each desktop of the last inventory. A file without any holds layouts
    /// under numbers that name no desktop: one entry is given to the only desktop, and more than
    /// one entry or desktop leaves them in the file, unused.
    pub(super) fn remember_workspace_numbers(&mut self) {
        let numbers = self.translator.workspace_numbers();
        if !self.translator.numbers_from_file || numbers.is_empty() {
            return;
        }
        // Earlier versions stored the layout from before the first inventory as well, under a
        // number that no desktop ever had.
        let mut stored = self.store.config.stored_workspaces();
        stored.remove(&CoreWorkspaceId::SINGLE.raw());
        let stored: Vec<u32> = stored.into_iter().collect();
        if let ([old], [new]) = (
            &stored[..],
            &numbers.values().copied().collect::<Vec<_>>()[..],
        ) && !self.observed_once
            && self.store.config.desktop_numbers().is_empty()
        {
            self.store
                .config
                .renumber_workspaces(&[(*old, *new)].into(), 0);
        }
        if self.store.config.remember_desktops(&numbers) {
            self.schedule_save();
        }
    }

    pub(super) fn known_workspaces(&self) -> BTreeSet<CoreWorkspaceId> {
        let known = self.state.workspaces.iter();
        known.map(|workspace| workspace.id).collect()
    }
}
