// SPDX-License-Identifier: GPL-3.0-or-later
//! The layouts the session remembers: per output and per workspace, restored
//! from the configuration and written back to it.

use std::collections::BTreeSet;

use super::config_apply::initial_layout;
use super::*;
use crate::runtime::hud_controller::report;
use crate::wiring::frame_conciliation::trace::RelayoutCause;
use tessera_config::WorkspaceLayoutEntry;
use tessera_core::LayoutMemory;
use tessera_core::apply_command;
use tessera_core::model::SlotLayout;

impl App {
    /// Restores the persisted per-output layouts into the core state.
    ///
    /// The file keys layouts by output name because core output ids are not
    /// stable across sessions. Entries for outputs that are not connected, and
    /// entries naming a layout this build does not know, are left alone in the
    /// configuration. A plain layout name means the default main pane.
    ///
    /// The `restore-layouts-on-launch` preference decides whether the
    /// remembered layouts come back at all. With it off, the restoration does
    /// not run and the outputs keep the layout the configuration selects, the
    /// same one a first execution gets.
    pub(super) fn restore_output_layouts(&mut self) {
        self.output_layouts_unseeded =
            self.restore_layouts_on_launch() && self.translator.output_keys().is_empty();
        if !self.restore_layouts_on_launch() {
            return;
        }
        if !self.per_workspace_layouts_enabled() {
            self.restore_global_layout();
        }
        self.restore_monitor_entries(|_| true);
    }

    /// Restores the entry the file holds for each connected monitor `include` names.
    pub(super) fn restore_monitor_entries(&mut self, include: impl Fn(OutputId) -> bool) {
        let stored = self.store.profile_base().output_layout_entries();
        let found: Vec<_> = self
            .translator
            .output_keys()
            .iter()
            .filter(|(output, _)| include(**output))
            .filter_map(|(output, key)| Some((*output, stored.get(&key.key)?.clone())))
            .collect();
        for (output, stored) in found {
            if self.state.policy.arrangement == ArrangementMode::Shared {
                continue;
            }
            let slot = self.state.layout_slot(Some(output));
            let shared_options = self.state.effective(None).options;
            let options = self
                .state
                .layouts()
                .get(&slot)
                .map_or(shared_options, |entry| entry.options);
            let options = seeded_options(options, &stored);
            let entry = SlotLayout::new(stored.layout, stored.custom, options);
            if let Err(error) = self.apply(Command::RestoreSlot {
                workspace: slot.workspace,
                output: slot.output,
                entry,
            }) {
                tracing::warn!(%error, "remembered output layout not restored");
            }
        }
    }

    /// Shows the layouts that the active profile gives to monitors, on every workspace, over what
    /// the user has there. It runs after the entries of the user are restored.
    pub(super) fn show_profile_layouts(&mut self) -> Result<(), AppError> {
        if self.state.policy.arrangement == ArrangementMode::Shared {
            return Ok(());
        }
        for (key, layout) in self.store.profile_layouts() {
            let Some(output) = self.output_of_key(&key) else {
                continue;
            };
            self.state.slot_mut(Some(output));
            let entries = self.state.layouts().iter();
            let shown: Vec<_> = entries
                .filter(|(slot, _)| slot.output == Some(output))
                .map(|(slot, entry)| (*slot, entry.clone().with_profile_layout(layout)))
                .collect();
            for (slot, entry) in shown {
                self.apply(Command::RestoreSlot {
                    workspace: slot.workspace,
                    output: slot.output,
                    entry,
                })?;
            }
        }
        Ok(())
    }

    /// Startup skipped global memory when the previous set used workspace layouts.
    pub(super) fn seed_missing_global_layout(&mut self) {
        let initial = initial_layout(&self.store.profile_base());
        if let Some(layout) = initial {
            self.state.store_layout(
                None,
                None,
                SlotLayout::new(layout, None, Default::default()),
            );
        }
    }

    /// Options and splits need the global policy in force.
    pub(super) fn restore_seeded_global_layout(&mut self) {
        self.restore_global_layout();
        if let Some(layout) = self.store.profile_cycle_layout() {
            let entry = self.state.slot_mut(None);
            *entry = entry.clone().with_profile_layout(layout);
        }
    }

    /// Restores what one layout for every area keeps outside the entries of the outputs: the
    /// main pane of the shared layout and the splits. A main pane stored for another layout than
    /// the selected one stays in the file.
    fn restore_global_layout(&mut self) {
        let shared = self.state.effective(None);
        if let Some(stored) = self.store.config.every_output_entry()
            && stored.layout == shared.user().layout()
        {
            let mut entry = SlotLayout::new(
                stored.layout,
                stored.custom.clone(),
                seeded_options(shared.user().options, &stored),
            );
            if shared.shows_profile_layout() {
                entry = entry.with_profile_layout(shared.layout());
            }
            let restored = Command::RestoreSlot {
                workspace: self.state.layout_slot(None).workspace,
                output: None,
                entry,
            };
            if let Err(error) = self.apply(restored) {
                tracing::warn!(%error, "remembered main pane not restored");
            }
        }
        self.seed_splits(&self.known_workspaces(), |_| true);
    }

    /// Restores what the file holds for monitors the session sees for the first time after
    /// its start. Their slots were just created from the shared layout, and the next save
    /// would write that over their entries.
    pub(super) fn restore_late_monitors(
        &mut self,
        late: &BTreeSet<OutputId>,
    ) -> Result<(), AppError> {
        if late.is_empty() {
            return Ok(());
        }
        let loaded = self.state.custom_layout_keys();
        let restores = self.restore_layouts_on_launch();
        if restores {
            self.restore_monitor_entries(|output| late.contains(&output));
        }
        if restores || self.per_workspace_layouts_enabled() {
            self.seed_splits(&self.known_workspaces(), |output| late.contains(&output));
        }
        self.seed_layouts_from_config(true, None, Some(late))?;
        self.show_profile_layouts()?;
        if self.state.custom_layout_keys() != loaded {
            self.resume_custom_layouts();
        }
        Ok(())
    }

    fn connected_monitors(&self) -> BTreeSet<OutputId> {
        self.translator.output_keys().keys().copied().collect()
    }

    /// Whether the remembered per-output layouts come back when the session
    /// reads the configuration.
    ///
    /// The stored preference decides; a configuration whose preferences cannot
    /// be decoded keeps the default, so a broken preference never drops the
    /// remembered layouts behind the user's back.
    pub(super) fn restore_layouts_on_launch(&self) -> bool {
        self.store
            .config
            .preferences()
            .map_or(true, |preferences| preferences.restore_layouts_on_launch)
    }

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
    /// give each monitor its own layout: a shared arrangement refuses them.
    pub(super) fn restore_monitors_after(
        &mut self,
        before: ArrangementMode,
    ) -> Result<(), AppError> {
        if before == self.state.policy.arrangement || before != ArrangementMode::Shared {
            return Ok(());
        }
        // Reading the entries again does not end what the user chose over the profile.
        let entries = self.state.layouts().iter();
        let chosen: Vec<_> = entries
            .filter(|(_, entry)| entry.is_over_profile())
            .map(|(slot, _)| *slot)
            .collect();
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

    /// Mirrors the per-output layouts of the connected outputs into the
    /// configuration and schedules its write when something changed.
    ///
    /// Only meaningful while outputs choose their layout independently; in
    /// the shared arrangement the cycle order already carries the selection.
    /// Persistence is best effort: a failed write must not undo a layout the
    /// user already sees applied.
    pub(super) fn persist_output_layouts(&mut self) {
        if self.state.policy.arrangement != ArrangementMode::IndependentPerOutput {
            return;
        }
        self.persist_monitor_entries(|_| true);
    }

    fn persist_monitor_entries(&mut self, include: impl Fn(tessera_core::OutputId) -> bool) {
        let mut changed = false;
        let global = self.state.policy.layout_memory == LayoutMemory::Global;
        for (output, key) in self.translator.output_keys() {
            let workspace = (!global).then(|| self.state.live_workspace(Some(*output)));
            let shown = self
                .state
                .layouts()
                .iter()
                .find(|(slot, _)| (slot.workspace, slot.output) == (workspace, Some(*output)));
            if include(*output)
                && let Some((_, shown)) = shown
            {
                let entry = stored_entry(shown.user());
                changed |= if shown.shows_profile_layout() {
                    self.store
                        .covered_layout_changed(&key.key, entry, &self.localizer)
                } else {
                    self.store.layout_changed(
                        |config| config.set_output_layout_entry(&key.key, entry),
                        &self.localizer,
                    )
                };
            }
        }
        if changed {
            self.schedule_save();
        }
    }

    /// Undoes an agent action, on the workspaces and monitors where it changed something, and
    /// saves the result: unlike a projection, the undo is a choice of the user.
    pub(crate) fn restore_arrangement(
        &mut self,
        snapshot: &tessera_control::ArrangementSnapshot,
    ) -> Result<(), tessera_core::mcp::RejectCode> {
        let restored: Vec<String> = snapshot
            .undone(&self.state)
            .filter_map(|(slot, entry)| {
                let shown = self.state.layouts().get(&slot)?.custom_key();
                entry
                    .custom_key()
                    .filter(|key| shown != Some(*key))
                    .map(str::to_owned)
            })
            .collect();
        self.apply_control_commands(snapshot.commands(&self.state), None)?;
        snapshot.restore_hidden(&mut self.state);
        // The profile can be another one than at the action.
        if let Err(error) = self.show_profile_layouts() {
            report(&self.localizer, &error);
        }
        if self.state.policy.arrangement == ArrangementMode::Shared {
            self.persist_monitor_entries(|output| {
                snapshot
                    .entries
                    .keys()
                    .any(|slot| slot.output == Some(output) && slot.workspace.is_none())
            });
        } else {
            self.persist_output_layouts();
        }
        self.persist_workspace_layouts();
        // A restored custom layout is told that it owns the arrangement again. A running
        // evaluation of the layout it replaces is discarded when it ends.
        if self
            .require(crate::extensions::Feature::CUSTOM_LAYOUTS)
            .is_ok()
        {
            for key in restored {
                if let Some(layout) = self.layouts.layout(&key).cloned() {
                    self.layouts.activate(layout);
                }
            }
        }
        // A flush the backend fails leaves the rest queued for the next tick.
        let _ = self.retile_all(RelayoutCause::WorkspaceLayout);
        Ok(())
    }

    pub(super) fn persist_workspace_layouts(&mut self) {
        self.persist_layouts_of(None);
    }

    /// Writes the entry of one workspace; the rest of the file stays as it is.
    pub(super) fn persist_workspace_layout(&mut self, workspace: CoreWorkspaceId) {
        self.persist_layouts_of(Some(workspace));
    }

    fn persist_layouts_of(&mut self, only: Option<CoreWorkspaceId>) {
        // With `per-workspace-layouts` off the entries of the workspaces are left
        // alone: turning the preference on later finds them intact.
        if !self.per_workspace_layouts_enabled() {
            // Preferences that do not decode read as off: nothing is written behind the user's back.
            if self.store.config.preferences().is_ok() {
                self.persist_global_layout();
            }
            return;
        }
        let workspaces: BTreeSet<CoreWorkspaceId> = match only {
            // A monitor may show the layout of another workspace than the active one.
            Some(workspace) => {
                let outputs = self.translator.output_keys().keys();
                let live = outputs.map(|output| self.state.area_key(workspace, *output).0);
                live.chain([workspace]).collect()
            }
            None => {
                let mut all: BTreeSet<_> = self
                    .state
                    .layouts()
                    .keys()
                    .filter_map(|slot| slot.workspace)
                    .collect();
                all.insert(self.state.workspace);
                all
            }
        };
        let mut changed = false;
        for workspace in workspaces {
            // The number from before the first inventory, which no named desktop ever has.
            if self.translator.numbers_from_file && workspace == CoreWorkspaceId::SINGLE {
                continue;
            }
            let Some(saved) = self.state.workspace_layout(workspace) else {
                continue;
            };
            let entry = |output| {
                let entry = self.state.stored_layout(Some(workspace), output);
                stored_entry(entry.unwrap_or(&SlotLayout::default()))
            };
            changed |= self.store.layout_changed(
                |config| config.set_workspace_layout_entry(workspace.raw(), entry(None)),
                &self.localizer,
            );
            for output in saved.per_output.keys() {
                if let Some(key) = self.translator.output_keys().get(output) {
                    let name = &key.key;
                    changed |= self.store.layout_changed(
                        |config| {
                            config.set_workspace_output_layout_entry(
                                workspace.raw(),
                                name,
                                entry(Some(*output)),
                            )
                        },
                        &self.localizer,
                    );
                }
            }
        }
        // The BSP split positions ride along with the workspace entry that
        // already exists for them; a workspace without one stores nothing.
        changed |= self.persist_splits();
        if changed {
            self.schedule_save();
        }
    }

    /// Writes what one layout for every area shows: the shared layout, the layout and main pane
    /// of each output, or the shared ones, and the splits.
    fn persist_global_layout(&mut self) {
        self.persist_output_layouts();
        let shared = self.state.effective(None).without_profile_layout();
        // The next start selects this layout, and gives it the main pane stored below.
        let mut changed = initial_layout(&self.store.profile_base()) != Some(shared.layout())
            && self
                .store
                .edit_prefs(|prefs| shared.layout().key().clone_into(&mut prefs.active_layout))
                .is_ok();
        if self.state.policy.arrangement == ArrangementMode::Shared {
            changed |= self.store.layout_changed(
                |config| config.set_every_output_entry(stored_entry(&shared)),
                &self.localizer,
            );
        }
        changed |= self.persist_splits();
        if changed {
            self.schedule_save();
        }
    }

    /// Whether `per-workspace-layouts` is on. Absent, it is on; a
    /// configuration whose preferences cannot be decoded
    /// reads as off, so nothing is written behind the user's back.
    pub(super) fn per_workspace_layouts_enabled(&self) -> bool {
        self.store
            .config
            .preferences()
            .is_ok_and(|prefs| prefs.per_workspace_layouts)
    }

    /// Projects `per-workspace-layouts` onto the core's [`LayoutMemory`] policy.
    ///
    /// Turning the memory on from off also seeds the saved layouts of the
    /// other workspaces; the current workspace keeps the layout it shows
    /// instead of jumping to its saved entry, and that layout is written.
    pub(super) fn sync_layout_memory(&mut self) -> Result<(), AppError> {
        let memory = if self.per_workspace_layouts_enabled() {
            LayoutMemory::PerWorkspace
        } else {
            LayoutMemory::Global
        };
        let turned_on = memory == LayoutMemory::PerWorkspace
            && self.state.policy.layout_memory == LayoutMemory::Global;
        // The policy produces no effect worth queueing, so the reducer is
        // called directly instead of through `apply`.
        apply_command(&mut self.state, Command::SetLayoutMemory(memory))
            .map_err(|error| AppError::command(&error))?;
        if turned_on {
            self.seed_layouts_from_config(false, None, None)?;
            self.resume_custom_layouts();
            // The layout kept on screen is now what this workspace remembers;
            // the file must say so too, or a restart brings back the older
            // entry. Still before a reload's projection, so the state is what
            // the user sees, not `layouts[0]`. A switch of policy, not a
            // burst of changes: it is written at once.
            self.persist_workspace_layouts();
            self.flush_scheduled_save(true);
        }
        Ok(())
    }

    /// Seeds runtime layout memory from configuration when the preference is enabled.
    pub fn seed_workspace_layouts(&mut self) -> Result<(), AppError> {
        self.seed_layouts_from_config(true, None, None)
    }

    /// Fills the runtime layout memory from the saved entries.
    ///
    /// `apply_active` says what happens to the active workspace: at startup its
    /// saved entry fills the slot on screen; when the preference is turned on at runtime the
    /// workspace is left out, so the layout on screen stays. `late` limits it to
    /// those workspaces, which the session does not know yet. `monitors` limits it to the entries
    /// of those monitors, and leaves the shared entries and the splits as they are.
    pub(super) fn seed_layouts_from_config(
        &mut self,
        apply_active: bool,
        late: Option<&BTreeSet<CoreWorkspaceId>>,
        monitors: Option<&BTreeSet<OutputId>>,
    ) -> Result<(), AppError> {
        self.diagnostics.clear_workspace_layout_warnings();
        if !self.per_workspace_layouts_enabled() {
            return Ok(());
        }
        if self.state.workspace_count().is_none() {
            // No entry can be checked against the session yet: the first observation that
            // knows the workspaces seeds them.
            self.workspace_layouts_unseeded |= apply_active;
            return Ok(());
        }
        let known = self.known_workspaces();
        let wanted = late.unwrap_or(&known);
        self.workspace_layouts_unseeded = false;
        let stored = self.store.config.workspace_layout_entries();
        if apply_active && monitors.is_none() {
            self.seed_splits(wanted, |_| true);
        }
        for (index, entry) in stored {
            let target_ws = CoreWorkspaceId::new(index);
            if !wanted.contains(&target_ws) {
                // A desktop known by name is absent while it has no window.
                if !known.contains(&target_ws) && !self.translator.numbers_from_file {
                    self.diagnostics.warn_workspace_out_of_range(index);
                }
                continue;
            }
            let shared = self.state.effective(None);
            let base_options = shared.user().options;
            let options = seeded_options(base_options, &entry);
            let stays = |output| !apply_active && target_ws == self.state.live_workspace(output);
            let entries: Vec<_> = self
                .store
                .config
                .workspace_output_layout_entries(index)
                .into_iter()
                .filter_map(|(name, stored)| {
                    let output = self.output_of_key(&name)?;
                    (monitors.is_none_or(|monitors| monitors.contains(&output))
                        && !stays(Some(output)))
                    .then_some((output, stored))
                })
                .collect();
            let shared_stays = monitors.is_some() || stays(None);
            for (output, stored) in entries {
                if self.state.policy.arrangement == ArrangementMode::Shared {
                    continue;
                }
                let options = seeded_options(base_options, &stored);
                self.apply(Command::RestoreSlot {
                    workspace: Some(target_ws),
                    output: Some(output),
                    entry: SlotLayout::new(stored.layout, stored.custom, options),
                })?;
            }
            if shared_stays {
                continue;
            }
            // Docking can save a workspace ratio before the profile switch.
            // Restore that entry beneath the shared profile, as for global memory.
            let mut restored = SlotLayout::new(entry.layout, entry.custom, options);
            if target_ws == self.state.live_workspace(None) && shared.shows_profile_layout() {
                restored = restored.with_profile_layout(shared.layout());
            }
            self.apply(Command::RestoreSlot {
                workspace: Some(target_ws),
                output: None,
                entry: restored,
            })?;
        }
        Ok(())
    }
}

/// The configuration form of a layout, its options and the custom layout over it.
fn stored_entry(entry: &SlotLayout) -> WorkspaceLayoutEntry {
    WorkspaceLayoutEntry {
        layout: entry.layout(),
        main_pane_ratio: Some(entry.options.main_pane_ratio),
        main_pane_count: u32::try_from(entry.options.main_pane_count).ok(),
        custom: entry.custom_key().map(str::to_owned),
    }
}

/// The inverse of [`stored_entry`]: the stored form omits options equal to the
/// defaults, so a missing one means the default, not the options in use.
fn seeded_options(
    base: tessera_core::layout::LayoutOptions,
    entry: &WorkspaceLayoutEntry,
) -> tessera_core::layout::LayoutOptions {
    let defaults = tessera_core::layout::LayoutOptions::default();
    tessera_core::layout::LayoutOptions {
        main_pane_ratio: entry.main_pane_ratio.unwrap_or(defaults.main_pane_ratio),
        main_pane_count: entry
            .main_pane_count
            .map_or(defaults.main_pane_count, |count| count as usize),
        ..base
    }
}
