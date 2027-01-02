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
        let focused_before = self.state.active_window();
        let outputs_before_ids: Vec<OutputId> =
            self.state.outputs.iter().map(|output| output.id).collect();
        let delta = self.state.observe(change);
        let focused = self.state.active_window();
        if focused != focused_before {
            // A shortcut acts on this window, which lags behind the system's foreground window.
            tracing::debug!(window = focused.map_or(0, WindowId::raw), "focus observed");
        }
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
            let monitor_set_changed = self.state.outputs.len() != outputs_before_ids.len()
                || self
                    .state
                    .outputs
                    .iter()
                    .any(|output| !outputs_before_ids.contains(&output.id));
            if monitor_set_changed {
                self.forget_restore_areas();
            }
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
}

mod outputs;
#[cfg(test)]
mod tests;
mod topology;
mod translator;
pub(in crate::wiring) use translator::{MonitorChange, ObservationTranslator};
mod windows;
#[cfg(test)]
use windows::hold_planned_outputs;
