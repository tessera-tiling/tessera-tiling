// SPDX-License-Identifier: GPL-3.0-or-later
//! Capture, restore and persistence of layout profiles for monitor topologies.

use super::{App, AppError, Command, RelayoutCause};

impl App {
    pub(super) fn monitor_scope(
        &self,
        profile: &tessera_core::model::TopologyProfile,
    ) -> tessera_core::TilingScope {
        use tessera_core::TilingScope;
        profile
            .scoped_output
            .as_ref()
            .and_then(|output| self.monitor_key(output.as_str()))
            .and_then(|key| self.output_of_key(key))
            .map_or(TilingScope::AllOutputs, TilingScope::Output)
    }

    pub(in crate::wiring) fn apply_topology(
        &mut self,
        new_topology_key: tessera_core::model::TopologyKey,
    ) -> Result<(), AppError> {
        if self.observed_once
            && let Some(prev_key) = self.current_topology_key.clone()
            && prev_key != new_topology_key
        {
            // The values of the user: a context profile sets its own again on every set of monitors.
            let mut active_profile = tessera_core::model::TopologyProfile::capture(
                &self.state,
                self.store.profile_base().window_margin_size,
            );
            if let tessera_core::TilingScope::Output(id) = self.state.policy.scope {
                active_profile.scoped_output = self.translator.previous_output_key(&prev_key, id);
            }
            self.adopt_topology_profile(&new_topology_key);
            let mut restored = self.topology_profiles.on_outputs_changed(
                &prev_key,
                &new_topology_key,
                active_profile,
            );
            if let Some(profile) = &mut restored {
                let changed_memory = self.state.policy.layout_memory != profile.layout_memory;
                let per_workspace =
                    profile.layout_memory == tessera_core::LayoutMemory::PerWorkspace;
                if let Err(error) = self.keep_monitor_settings_local(per_workspace, profile.gap) {
                    tracing::warn!(%error, "monitor settings could not be recorded for sync");
                }
                if changed_memory {
                    self.store
                        .edit_prefs(|prefs| prefs.per_workspace_layouts = per_workspace)?;
                }
                let scope = self.monitor_scope(profile);
                // Updating policy creates live slots. Start from the global layout
                // before that happens. A saved workspace layout still wins below.
                let active = Some(self.state.workspace);
                if changed_memory
                    && per_workspace
                    && self.state.stored_layout(active, None).is_none()
                {
                    self.state
                        .store_layout(active, None, self.state.effective(None));
                }
                // New monitor slots inherit the shared global entry during the update.
                let needs_global = changed_memory
                    && !per_workspace
                    && self.state.stored_layout(None, None).is_none();
                if needs_global {
                    self.seed_missing_global_layout();
                }
                self.state.update_policy(|policy| {
                    policy.layout_memory = profile.layout_memory;
                    policy.scope = scope;
                });
                if changed_memory && per_workspace {
                    // A start with global memory left the saved workspace slots on disk.
                    self.seed_workspace_layouts()?;
                    self.resume_custom_layouts();
                } else if changed_memory {
                    if needs_global {
                        self.restore_seeded_global_layout();
                    }
                    // Live slots initially inherit the shared layout. Restore each
                    // monitor before the first global save can overwrite its entry.
                    self.restore_monitor_entries(|_| true);
                    self.show_profile_layouts()?;
                    self.resume_custom_layouts();
                }
                if profile.workspace.is_none() {
                    profile.workspace = self.workspace_of_an_old_ratio(profile.main_pane_ratio);
                    if let Some(workspace) = profile.workspace {
                        profile.workspace_ratios.remove(&workspace);
                    }
                    self.topology_profiles
                        .save(new_topology_key.clone(), profile.clone());
                }
            }
            self.persist_topology_profiles();
            if let Some(profile) = restored {
                let active = self.state.layout_slot(None);
                let primary = profile
                    .main_pane_ratio
                    .map(|ratio| (profile.workspace, ratio));
                let others = profile
                    .workspace_ratios
                    .into_iter()
                    .map(|(id, ratio)| (Some(id), ratio));
                for (workspace, ratio) in primary.into_iter().chain(others) {
                    let mut slot = active;
                    slot.workspace = workspace;
                    if workspace.is_some() != active.workspace.is_some() {
                        continue;
                    }
                    let entry = self.state.layouts().get(&slot);
                    // Only the workspace on screen can start without a slot.
                    if entry.is_none() && slot != active {
                        continue;
                    }
                    let mut options = entry.map(|entry| entry.user().options).unwrap_or_default();
                    options.main_pane_ratio = tessera_core::commands::clamp_main_ratio(ratio);
                    self.apply(Command::RestoreSlotOptions {
                        workspace,
                        output: slot.output,
                        options,
                    })?;
                }
                self.persist_workspace_layouts();
                self.store.restore_monitor_gap(profile.gap);
                let gap = self.store.config.window_margin_size;
                self.state
                    .update_policy(|policy| policy.window_frame_margins.size = gap);
                self.frames.owe(RelayoutCause::OutputGeometry);
            }
        }
        self.current_topology_key = Some(new_topology_key);
        Ok(())
    }

    /// The workspace of a ratio saved without one: the only one that has this ratio, else the
    /// active one. `None` when all workspaces share a layout.
    fn workspace_of_an_old_ratio(&self, ratio: Option<f64>) -> Option<tessera_core::WorkspaceId> {
        let active = self.state.layout_slot(None);
        active.workspace?;
        let ratio = ratio?;
        let mut owners = self.state.layouts().iter().filter(|(slot, entry)| {
            slot.output == active.output
                && slot.workspace.is_some()
                && (entry.user().options.main_pane_ratio - ratio).abs() < 1e-9
        });
        match (owners.next(), owners.next()) {
            (Some((only, _)), None) => only.workspace,
            _ => active.workspace,
        }
    }

    pub(in crate::wiring) fn persist_topology_profiles(&mut self) {
        let mut map = std::collections::BTreeMap::new();
        for (key, profile) in self.topology_profiles.iter() {
            let layout_memory = match profile.layout_memory {
                tessera_core::LayoutMemory::Global => "global",
                tessera_core::LayoutMemory::PerWorkspace => "per-workspace",
            };
            let scope = if profile.scoped_output.is_some() {
                "output"
            } else {
                "all-outputs"
            };
            let mut fields = std::collections::BTreeMap::from([
                (
                    "layout-memory".to_owned(),
                    tessera_config::RawValue::String(layout_memory.to_owned()),
                ),
                (
                    "gap".to_owned(),
                    tessera_config::RawValue::Unsigned(u64::from(profile.gap)),
                ),
                (
                    "scope".to_owned(),
                    tessera_config::RawValue::String(scope.to_owned()),
                ),
            ]);
            if let Some(output) = &profile.scoped_output {
                fields.insert(
                    "scope-output".to_owned(),
                    tessera_config::RawValue::String(output.as_str().to_owned()),
                );
            }
            if let Some(ratio) = profile.main_pane_ratio {
                let ratio = tessera_config::RawValue::Float(ratio);
                fields.insert("main-pane-ratio".to_owned(), ratio);
            }
            if let Some(workspace) = profile.workspace {
                let number = tessera_config::RawValue::Unsigned(workspace.raw().into());
                fields.insert("workspace".to_owned(), number);
            }
            if !profile.workspace_ratios.is_empty() {
                let ratios = profile.workspace_ratios.iter().map(|(id, ratio)| {
                    (
                        id.raw().to_string(),
                        tessera_config::RawValue::Float(*ratio),
                    )
                });
                fields.insert(
                    "workspace-ratios".to_owned(),
                    tessera_config::RawValue::Mapping(ratios.collect()),
                );
            }
            map.insert(
                key.as_storage_id(),
                tessera_config::RawValue::Mapping(fields),
            );
        }
        self.store.config.extra.insert(
            tessera_config::TOPOLOGY_PROFILES_KEY.to_owned(),
            tessera_config::RawValue::Mapping(map),
        );
        self.schedule_save();
    }
}
