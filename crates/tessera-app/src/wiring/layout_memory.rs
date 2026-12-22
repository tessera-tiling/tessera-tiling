// SPDX-License-Identifier: GPL-3.0-or-later
//! The layouts the session remembers: per output and per workspace, restored
//! from the configuration and written back to it.

use std::collections::BTreeSet;

use super::config_apply::initial_layout;
use super::*;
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
        if !self.restore_layouts_on_launch() {
            return;
        }
        if !self.per_workspace_layouts_enabled() {
            self.restore_global_layout();
        }
        self.restore_monitor_entries(|_| true);
    }

    /// Restores the entry the file holds for each connected monitor `include` names.
    fn restore_monitor_entries(&mut self, include: impl Fn(OutputId) -> bool) {
        let stored = self.store.config.output_layout_entries();
        let found: Vec<_> = self
            .translator
            .output_keys()
            .iter()
            .filter(|(output, _)| include(**output))
            .filter_map(|(output, key)| {
                let entry = std::iter::once(&key.key)
                    .chain(&key.legacy)
                    .find_map(|name| stored.get(name))?;
                Some((*output, entry.clone()))
            })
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

    /// Restores what one layout for every area keeps outside the entries of the outputs: the
    /// main pane of the shared layout and the splits. A main pane stored for another layout than
    /// the selected one stays in the file.
    fn restore_global_layout(&mut self) {
        let shared = self.state.effective(None);
        if let Some(stored) = self.store.config.every_output_entry()
            && stored.layout == shared.layout()
        {
            let restored = Command::RestoreSlot {
                workspace: self.state.layout_slot(None).workspace,
                output: None,
                entry: SlotLayout::new(
                    stored.layout,
                    stored.custom.clone(),
                    seeded_options(shared.options, &stored),
                ),
            };
            if let Err(error) = self.apply(restored) {
                tracing::warn!(%error, "remembered main pane not restored");
            }
        }
        self.seed_splits(|_| true);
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
            self.seed_splits(|output| late.contains(&output));
        }
        self.seed_layouts_from_config(true, Some(late))?;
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
    fn restore_layouts_on_launch(&self) -> bool {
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
            self.seed_layouts_from_config(false, Some(&self.connected_monitors()))?;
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
        self.restore_output_layouts();
        self.seed_layouts_from_config(true, Some(&self.connected_monitors()))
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
        let workspace = self.state.layout_slot(None).workspace;
        for (output, key) in self.translator.output_keys() {
            if include(*output)
                && let Some(entry) = self.state.stored_layout(workspace, Some(*output))
            {
                let entry = stored_entry(
                    tessera_core::OutputLayout {
                        layout: entry.layout(),
                        options: entry.options,
                    },
                    entry.custom_key().map(str::to_owned),
                );
                changed |= self.store.layout_changed(
                    |config| config.set_output_layout_entry(&key.key, entry),
                    &self.localizer,
                );
            }
        }
        if changed {
            self.schedule_save();
        }
    }

    /// Puts back what an agent action changed, on the workspaces and monitors where it changed
    /// it, and saves it: unlike a projection, the undo is a choice of the user.
    pub(crate) fn restore_arrangement(
        &mut self,
        snapshot: &tessera_control::ArrangementSnapshot,
    ) -> Result<(), tessera_core::mcp::RejectCode> {
        self.apply_control_commands(snapshot.commands(&self.state), None)?;
        snapshot.restore_hidden(&mut self.state);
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
            for entry in snapshot.entries.values() {
                if let Some(key) = entry.custom_key()
                    && let Some(layout) = self.layouts.layout(key).cloned()
                {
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
            Some(workspace) => [workspace].into(),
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
            let Some(saved) = self.state.workspace_layout(workspace) else {
                continue;
            };
            let custom = |output| {
                self.state
                    .stored_layout(Some(workspace), output)?
                    .custom_key()
                    .map(str::to_owned)
            };
            changed |= self.store.layout_changed(
                |config| {
                    config.set_workspace_layout_entry(
                        workspace.raw(),
                        stored_entry(saved.shared, custom(None)),
                    )
                },
                &self.localizer,
            );
            for (output, layout) in &saved.per_output {
                if let Some(key) = self.translator.output_keys().get(output) {
                    let name = &key.key;
                    changed |= self.store.layout_changed(
                        |config| {
                            config.set_workspace_output_layout_entry(
                                workspace.raw(),
                                name,
                                stored_entry(*layout, custom(Some(*output))),
                            )
                        },
                        &self.localizer,
                    );
                }
            }
        }
        // The BSP split positions ride along with the workspace entry that
        // already exists for them; a workspace without one stores nothing.
        for ((workspace, output), area) in &self.state.areas {
            let Some(key) = self.translator.output_keys().get(output) else {
                continue;
            };
            for (split_key, ratios) in stored_splits(&key.key, area) {
                changed |= self.store.layout_changed(
                    |config| config.set_bsp_splits(workspace.raw(), &split_key, &ratios),
                    &self.localizer,
                );
            }
        }
        if changed {
            self.schedule_save();
        }
    }

    /// Writes what one layout for every area shows: the shared layout, the layout and main pane
    /// of each output, or the shared ones, and the splits.
    fn persist_global_layout(&mut self) {
        self.persist_output_layouts();
        let shared = self.state.effective(None);
        // The next start selects this layout, and gives it the main pane stored below.
        let mut changed = initial_layout(&self.store.config) != Some(shared.layout())
            && self
                .store
                .edit_prefs(|prefs| shared.layout().key().clone_into(&mut prefs.active_layout))
                .is_ok();
        if self.state.policy.arrangement == ArrangementMode::Shared {
            changed |= self.store.layout_changed(
                |config| {
                    config.set_every_output_entry(stored_entry(
                        tessera_core::OutputLayout {
                            layout: shared.layout(),
                            options: shared.options,
                        },
                        self.state.custom_layout_key(None).map(str::to_owned),
                    ))
                },
                &self.localizer,
            );
        }
        for ((workspace, output), area) in &self.state.areas {
            let Some(key) = self.translator.output_keys().get(output) else {
                continue;
            };
            for (split_key, ratios) in stored_splits(&key.key, area) {
                changed |= self.store.layout_changed(
                    |config| {
                        config.set_every_output_splits(
                            shared.layout(),
                            workspace.raw(),
                            &split_key,
                            &ratios,
                        )
                    },
                    &self.localizer,
                );
            }
        }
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
            self.seed_layouts_from_config(false, None)?;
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
        self.seed_layouts_from_config(true, None)
    }

    /// Fills the runtime layout memory from the saved entries.
    ///
    /// `apply_active` says what happens to the active workspace: at startup its
    /// saved entry fills the slot on screen; when the preference is turned on at runtime the
    /// workspace is left out, so the layout on screen stays. `monitors` limits it to the entries
    /// of those monitors, and leaves the shared entries and the splits as they are.
    fn seed_layouts_from_config(
        &mut self,
        apply_active: bool,
        monitors: Option<&BTreeSet<OutputId>>,
    ) -> Result<(), AppError> {
        self.diagnostics.clear_workspace_layout_warnings();
        if !self.per_workspace_layouts_enabled() {
            return Ok(());
        }
        let Some(workspace_count) = self.state.workspace_count() else {
            // No entry can be checked against the session yet: the first observation that
            // knows the workspaces seeds them.
            self.workspace_layouts_unseeded |= apply_active;
            return Ok(());
        };
        self.workspace_layouts_unseeded = false;
        let stored = self.store.config.workspace_layout_entries();
        if apply_active && monitors.is_none() {
            self.seed_splits(|_| true);
        }
        for (index, entry) in stored {
            if index >= workspace_count {
                self.diagnostics.warn_workspace_out_of_range(index);
                continue;
            }
            if !apply_active && index == self.state.workspace.raw() {
                continue;
            }
            let base_options = self.state.effective(None).options;
            let options = seeded_options(base_options, &entry);
            let target_ws = CoreWorkspaceId::new(index);
            // An entry an earlier build wrote under the legacy key goes first, so the entry
            // under the current key wins when both exist.
            let mut entries: Vec<_> = self
                .store
                .config
                .workspace_output_layout_entries(index)
                .into_iter()
                .filter_map(|(name, stored)| {
                    let (output, legacy) = self.output_of_key(&name)?;
                    monitors
                        .is_none_or(|monitors| monitors.contains(&output))
                        .then_some((output, legacy, stored))
                })
                .collect();
            entries.sort_by_key(|(_, legacy, _)| !legacy);
            for (output, _, stored) in entries {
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
            if monitors.is_some() {
                continue;
            }
            self.apply(Command::RestoreSlot {
                workspace: Some(target_ws),
                output: None,
                entry: SlotLayout::new(entry.layout, entry.custom, options),
            })?;
        }
        Ok(())
    }

    /// Hands the stored BSP split positions and line weights to the areas of the connected
    /// monitors `include` names; a tree takes the positions once it has the shape they
    /// describe.
    fn seed_splits(&mut self, include: impl Fn(OutputId) -> bool) {
        let config = &self.store.config;
        let stored: Vec<(u32, String, Vec<u16>)> = if self.per_workspace_layouts_enabled() {
            (0..self.state.workspace_count().unwrap_or(0))
                .flat_map(|index| {
                    let splits = config.bsp_splits(index);
                    splits
                        .into_iter()
                        .map(move |(name, ratios)| (index, name, ratios))
                })
                .collect()
        } else {
            config.every_output_splits()
        };
        let mut entries = Vec::new();
        for (index, name, ratios) in stored {
            // `output` holds BSP split positions, `output:layout` the line
            // weights of that layout.
            let (output_name, layout) = match name.rsplit_once(':') {
                Some((output_name, key)) => match tessera_core::layout::LayoutId::from_key(key) {
                    Some(layout) => (output_name, Some(layout)),
                    None => continue,
                },
                None => (name.as_str(), None),
            };
            let Some((output, legacy)) = self.output_of_key(output_name) else {
                continue;
            };
            if include(output) {
                entries.push((legacy, index, output, layout, ratios));
            }
        }
        // Legacy keys first: the entry under the current key wins when both exist.
        entries.sort_by_key(|(legacy, ..)| !legacy);
        for (_, index, output, layout, ratios) in entries {
            let workspace = CoreWorkspaceId::new(index);
            match layout {
                Some(layout) => {
                    self.state
                        .areas
                        .entry((workspace, output))
                        .or_default()
                        .weights
                        .insert(layout, ratios);
                }
                None => self
                    .state
                    .areas
                    .entry((workspace, output))
                    .or_default()
                    .bsp
                    .get_or_insert_with(Default::default)
                    .remember(&ratios),
            }
        }
    }

    /// The output a stored key names, and whether that key is a legacy one an earlier build
    /// wrote (see `OutputStorageKey`).
    fn output_of_key(&self, name: &str) -> Option<(OutputId, bool)> {
        self.translator
            .output_keys()
            .iter()
            .find_map(|(output, key)| {
                if key.key == name {
                    Some((*output, false))
                } else {
                    key.legacy
                        .iter()
                        .any(|legacy| legacy == name)
                        .then_some((*output, true))
                }
            })
    }
}

/// The configuration form of a layout, its options and the custom layout over it.
fn stored_entry(
    layout: tessera_core::OutputLayout,
    custom: Option<String>,
) -> WorkspaceLayoutEntry {
    WorkspaceLayoutEntry {
        layout: layout.layout,
        main_pane_ratio: Some(layout.options.main_pane_ratio),
        main_pane_count: u32::try_from(layout.options.main_pane_count).ok(),
        custom,
    }
}

/// The splits of an area of the output `key`, each under the key the configuration stores it.
fn stored_splits(key: &str, area: &tessera_core::model::Area) -> Vec<(String, Vec<u16>)> {
    let tree = area
        .bsp
        .iter()
        .map(|tree| (key.to_owned(), tree.stored_ratios().to_vec()));
    let lines = area
        .weights
        .iter()
        .map(|(layout, weights)| (format!("{key}:{}", layout.key()), weights.clone()));
    tree.chain(lines).collect()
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
