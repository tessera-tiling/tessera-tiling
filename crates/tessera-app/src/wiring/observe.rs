// SPDX-License-Identifier: GPL-3.0-or-later
//! Backend observation: seeding core state from one backend snapshot and the
//! runtime identity assignment that survives output hotplug.
//!
//! The session never infers topology on its own. Every observation starts from
//! a backend snapshot, assigns runtime-only identities to the connected
//! outputs, and mirrors the result into the core state the reducer works on.

use super::*;
use crate::wiring::frame_conciliation::trace::RelayoutCause;
use tessera_backend::facets::WorkAreaSource;
use tessera_core::rules::FloatReason;

fn should_float_with_instance_identity(
    window: &Window,
    rules: &tessera_core::rules::WindowRuleSet,
    title: &str,
    size: (u32, u32),
) -> FloatReason {
    let reason = should_float_with_title_and_size(window, rules, Some(title), size);
    if !reason.floats() && instance_identity_floats(window, rules, title) {
        return FloatReason::ConfiguredFloating;
    }
    reason
}

pub(super) fn instance_identity_floats(
    window: &Window,
    rules: &tessera_core::rules::WindowRuleSet,
    title: &str,
) -> bool {
    let instance = &*window.observed.identity.instance;
    let class = &*window.observed.identity.class;
    if instance.is_empty() || instance == class {
        return false;
    }

    let identity = tessera_core::model::ApplicationIdentity::from_wm_class(instance);
    let role = window.window_role();
    rules.matches_identity(&identity, role, Some(title))
        && rules
            .should_float_identity(&identity, role, Some(title))
            .floats()
}

impl App {
    /// Seeds core state from one backend snapshot before actions can apply.
    ///
    /// A session without an inventory (an unreachable backend) observes nothing: the
    /// state stays as it is and claims no window, output or workspace.
    pub(super) fn observe_backend(&mut self) -> Result<(), AppError> {
        if !self.observed_once {
            self.restore_workspace_numbers();
        }
        let snapshot = match self.backend.snapshot() {
            Ok(snapshot) => snapshot,
            Err(tessera_backend::BackendError::NoInventory) => {
                self.missing_monitors();
                return Ok(());
            }
            Err(error) => return Err(AppError::backend_operation(error)),
        };
        self.capture(&snapshot);
        self.observe_backend_snapshot(snapshot)
    }

    /// Hands the conciliator a fresh inventory read.
    ///
    /// Called as soon as the inventory is read, before its events are
    /// applied, so every reconciliation compares orders with the newest
    /// observation. The answers to requests sent before this read are
    /// learned now: the read is at least as recent as each of them.
    pub(super) fn capture(&mut self, snapshot: &tessera_backend::Snapshot) {
        // A hide the inventory shows applied moved the frame itself: renew
        // before any reconciliation can count that divergence.
        for window in self.decorations.observe(snapshot) {
            self.frames.conciliator.renew_frame(window);
        }
        self.frames.capture(snapshot);
    }

    /// Mirrors one backend snapshot into the core state via [`Session::observe`].
    pub(crate) fn observe_backend_snapshot(
        &mut self,
        snapshot: tessera_backend::Snapshot,
    ) -> Result<(), AppError> {
        let unseen: Vec<_> = snapshot
            .outputs
            .iter()
            .map(|output| output.output)
            .filter(|output| self.translator.output_id(*output).is_none())
            .collect();
        self.remember_monitor_choices();
        let (outputs, labels_changed) = self
            .translator
            .translate_outputs(
                &snapshot,
                &self.backend,
                &self.localizer,
                &mut self.diagnostics,
            )
            .map_err(|outputs::OutputIdentitySpaceExhausted| {
                AppError::backend_runtime(
                    self.localizer
                        .text(crate::message_ids::OUTPUT_IDENTITY_SPACE_EXHAUSTED),
                )
            })?;
        if labels_changed {
            self.record_preferences_change(SessionChange::Outputs);
        }
        self.follow_monitor_names();
        // Before anything is saved: the layouts of another monitor must not go under a new key.
        let mut late: std::collections::BTreeSet<_> = unseen
            .into_iter()
            .filter_map(|output| self.translator.output_id(output))
            .collect();
        self.forget_changed_monitors(&mut late);

        let ignore_menu_bar = self
            .store
            .config
            .preferences()
            .is_ok_and(|p| p.ignore_menu_bar);
        let work_area_source = self
            .backend
            .output_geometry()
            .map(|geometry| geometry.work_area_source())
            .ok();
        if self.state.policy.ignore_menu_bar != ignore_menu_bar {
            self.state
                .update_policy(|policy| policy.ignore_menu_bar = ignore_menu_bar);
        }

        if self.observed_once {
            let bypass_struts = ignore_menu_bar
                && work_area_source == Some(WorkAreaSource::TesseraComputedFromReservations);
            if !bypass_struts {
                for output in &outputs {
                    let area = output.work_area(
                        ignore_menu_bar,
                        work_area_source.unwrap_or(WorkAreaSource::PlatformEnforcedReservation),
                    );
                    let space = output.coordinate_space(
                        ignore_menu_bar,
                        work_area_source.unwrap_or(WorkAreaSource::PlatformEnforcedReservation),
                    );
                    let area_changed = area.is_some_and(|a| {
                        self.state
                            .output_work_area(output.id)
                            .is_some_and(|prev| prev != a)
                    });
                    let space_changed = space.is_some_and(|s| {
                        self.state
                            .output_coordinate_space(output.id)
                            .is_some_and(|prev| prev != s)
                    });
                    if area_changed || space_changed {
                        self.frames.owe(RelayoutCause::OutputGeometry);
                        break;
                    }
                }
            }
            for prev in &self.state.outputs {
                if !outputs.iter().any(|o| o.id == prev.id)
                    && prev
                        .work_area(
                            ignore_menu_bar,
                            work_area_source.unwrap_or(WorkAreaSource::PlatformEnforcedReservation),
                        )
                        .is_some()
                {
                    self.frames.owe(RelayoutCause::OutputGeometry);
                    break;
                }
            }
            if outputs.iter().any(|output| {
                self.state
                    .output(output.id)
                    .is_some_and(|prev| prev.builtin != output.builtin)
            }) {
                self.frames.owe(RelayoutCause::ScreenPadding);
            }
        }

        let (workspaces, count_known) = self.translator.translate_workspaces(&snapshot);
        let fallback_output = ObservationTranslator::fallback_output(&outputs);
        let observed_workspace = CoreWorkspaceId::new(snapshot.workspace.raw());

        let previous_order: Vec<WindowId> = self.state.windows.keys().copied().collect();
        let mut refreshed =
            self.refresh_windows(&snapshot, &outputs, fallback_output, &previous_order);
        self.hold_unsatisfied_outputs(&mut refreshed, &outputs);
        // A keyboard grab by the guide can leave the desktop without an active
        // client. Keep the former target only while the session still holds it.
        let listed = |active: &WindowId| refreshed.iter().any(|window| window.id() == *active);
        let observed_active = self
            .guide_focus(snapshot.active_window.filter(listed))
            .filter(listed);

        if self.observed_once {
            let old_map: HashMap<_, _> = self
                .state
                .windows
                .values()
                .map(|w| {
                    (
                        w.id(),
                        (
                            self.state.window_placement(w).is_tiled(),
                            w.is_sticky(),
                            self.state.effective_membership(w),
                        ),
                    )
                })
                .collect();
            for w in &refreshed {
                if let Some(old) = old_map.get(&w.id())
                    && *old
                        != (
                            self.state.window_placement(w).is_tiled(),
                            w.is_sticky(),
                            self.state.effective_membership(w),
                        )
                {
                    self.frames.owe(RelayoutCause::WindowTopology);
                    break;
                }
            }
        }
        if self.observed_once
            && self
                .frames
                .membership_differs(&self.state, observed_workspace, &refreshed)
        {
            self.frames.owe(RelayoutCause::WindowTopology);
        }
        if self.observed_once && self.state.policy.new_windows_to_main {
            let pushed: Vec<_> = refreshed
                .iter()
                .filter(|window| {
                    self.state.window(window.id()).is_none()
                        && self.state.window_placement(window).is_tiled()
                        && self
                            .state
                            .effective_membership(window)
                            .contains(self.state.workspace)
                })
                .filter_map(|window| {
                    let main = *self.state.tiled_window_ids(window.output()).first()?;
                    let ws = self
                        .state
                        .effective_membership(window)
                        .workspace_or(self.state.workspace);
                    Some(((window.output(), ws), main))
                })
                .collect();
            for ((output, ws), main) in pushed {
                self.state
                    .areas
                    .entry(self.state.area_key(ws, output))
                    .or_default()
                    .previous_main = Some(main);
            }
        }
        if previous_order.len() != refreshed.len()
            || refreshed
                .iter()
                .any(|window| !previous_order.contains(&window.id()))
        {
            self.record_preferences_change(SessionChange::Windows);
        }

        let new_topology_key = tessera_core::model::TopologyKey::from_outputs(
            outputs.iter().map(|output| output.key.clone()),
        );
        let change = self.translator.build_snapshot(
            &self.backend,
            &snapshot,
            outputs,
            workspaces.clone(),
            count_known,
            refreshed,
            observed_active,
        );
        let outputs_before: std::collections::HashMap<WindowId, OutputId> = self
            .state
            .windows
            .iter()
            .map(|(id, window)| (*id, window.observed.output))
            .collect();
        let target_before = self.state.resolve_scope(None).ok();
        let custom_layouts = self.state.custom_layout_keys();
        let moved = self.translator.renumbered_workspaces(&snapshot);
        let renumbered = self.follow_renumbered_workspaces(&moved);
        // Which one was removed is not known without names, so no recorded number is certain.
        if count_known
            && snapshot.workspace_keys.is_empty()
            && workspaces.len() < self.state.workspaces.len()
        {
            self.monitors.forget_workspaces();
        }
        self.remember_workspace_numbers();
        // The observation goes on: the changed monitors are not told a second time.
        if let Err(error) = self.restore_late_workspaces(&workspaces) {
            crate::runtime::hud_controller::report(&self.localizer, &error);
        }
        let delta = self.state.observe(change);
        for &window in &delta.windows_changed {
            if let Some(output) = self.state.disprove_observed_limits(window)
                && self.custom_layout_of(Some(output)).is_none()
                && self.state.scope_contains(output)
            {
                self.push_retile(output, RelayoutCause::WindowTopology);
            }
        }
        self.remember_spanning_monitors();
        self.finish_restores();
        // An open Layouts page shows the layout its controls change, which follows the focus.
        if self.state.resolve_scope(None).ok() != target_before {
            self.record_preferences_change(SessionChange::Values);
        }
        if self.output_layouts_unseeded && !self.translator.output_keys().is_empty() {
            self.restore_output_layouts();
        }
        if self.workspace_layouts_unseeded && self.state.workspace_count().is_some() {
            self.seed_workspace_layouts()?;
            self.resume_custom_layouts();
        }
        self.restore_late_monitors(&late)?;
        self.persist_renamed_monitors();
        if renumbered {
            // A monitor that showed the shared layout of a removed workspace has its own now.
            self.persist_workspace_layouts();
            self.schedule_save();
        }
        if self.state.custom_layout_keys() != custom_layouts {
            self.resume_custom_layouts();
        }
        if delta.outputs_changed {
            self.record_preferences_change(SessionChange::Geometry);
        }
        self.trace_feedback(&outputs_before);
        if delta.active_workspace_changed {
            self.frames.drop_plan();
            if self.observed_once {
                self.frames.owe(RelayoutCause::WorkspaceChanged);
                self.persist_workspace_layouts();
            }
        }
        // Judged on this inventory: a Space change into native fullscreen is reported before
        // the window reads fullscreen.
        let space_changed = std::mem::take(&mut self.space_change_announcement_owed)
            || (delta.active_workspace_changed && self.observed_once);
        if space_changed {
            let silenced = self.state.layout_hud_silenced();
            tracing::debug!(event = "SpaceChangeLayoutHud", silenced);
            if self.state.policy.layout_hud
                && self.state.policy.layout_hud_on_space_change
                && !silenced
            {
                self.push_feedback(self.layout_notice(
                    self.state.effective(self.state.command_output()).layout(),
                    &self.localizer,
                ));
            }
        }
        self.prune_gone_windows(&previous_order);
        self.frames
            .drop_unconnected_outputs(&self.state.ordered_outputs());
        self.state.sync_bsp_trees();
        if !self.observed_once {
            self.adopt_topology_profile(&new_topology_key);
            if let Some(profile) = self.topology_profiles.get(&new_topology_key) {
                let scope = self.monitor_scope(profile);
                self.state.update_policy(|policy| policy.scope = scope);
            }
        }
        self.observe_monitors(&snapshot, new_topology_key)?;
        self.refresh_layout_suggestions();
        self.observed_once = true;

        Ok(())
    }

    fn monitor_scope(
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

    pub(super) fn apply_topology(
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

    pub(super) fn persist_topology_profiles(&mut self) {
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

mod outputs;
#[cfg(test)]
mod tests;
mod translator;
pub(in crate::wiring) use translator::{MonitorChange, ObservationTranslator};
mod windows;
#[cfg(test)]
use windows::hold_planned_outputs;
