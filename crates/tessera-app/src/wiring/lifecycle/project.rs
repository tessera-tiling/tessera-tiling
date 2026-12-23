// SPDX-License-Identifier: GPL-3.0-or-later
//! The projection of the configuration onto the session: start, reload, profile switch, reset and
//! preference change share one order.

use super::*;

impl App {
    /// Projects the configuration in effect onto the session, in one order:
    /// window rules, selector warnings, layout memory, settings to policy and
    /// the layout selection, per-output layouts, layout suggestions,
    /// per-workspace layouts, custom layouts, shortcuts, backend observation
    /// and the relayout. `cause` names the steps it skips.
    ///
    /// It reads no file and writes none. Run twice with no configuration
    /// change in between, the second run emits no effect.
    pub(crate) fn project(
        &mut self,
        cause: ProjectionCause,
    ) -> Result<Vec<ConfigDiagnostic>, AppError> {
        if self.stopped() {
            return Ok(Vec::new());
        }
        let policy_before = self.state.policy.clone();
        let layouts_before = self.state.layouts().clone();
        let diagnostics = match cause {
            ProjectionCause::Start => {
                self.project_start()?;
                Vec::new()
            }
            ProjectionCause::Reload | ProjectionCause::ProfileSwitch => {
                self.project_configuration()?
            }
            ProjectionCause::ResetLayouts => {
                self.state.reconcile_rules(&self.store.rule_set());
                self.state.end_profile_layouts();
                self.clear_custom_layout(None);
                self.project_config()?;
                self.show_profile_layouts()?;
                Vec::new()
            }
            ProjectionCause::PreferenceChange => {
                self.project_preferences()?;
                Vec::new()
            }
        };
        if cause == ProjectionCause::Reload {
            match self.register_shortcuts() {
                Ok(collisions) => report_shortcut_collisions(&self.localizer, &collisions),
                Err(error) => report(&self.localizer, &error),
            }
            if let Err(error) = self.observe_backend() {
                // The configuration is in force: the next observation pays its relayout.
                self.frames.owe(RelayoutCause::ConfigReload);
                return Err(error);
            }
        }
        match cause {
            // The controller tiles every output when it starts.
            ProjectionCause::Start => {}
            ProjectionCause::Reload => {
                self.retile_under_window_limit(RelayoutCause::ConfigReload)?;
            }
            ProjectionCause::ProfileSwitch => {
                self.retile_under_window_limit(RelayoutCause::ProfileSwitch)?;
            }
            ProjectionCause::ResetLayouts => {
                self.retile_under_window_limit(RelayoutCause::ResetLayouts)?;
            }
            ProjectionCause::PreferenceChange => {
                if self.state.policy.window_max_count != policy_before.window_max_count {
                    self.retile_under_window_limit(RelayoutCause::WindowLimit)?;
                } else if *self.state.policy != *policy_before
                    || *self.state.layouts() != layouts_before
                {
                    self.retile_all(RelayoutCause::Preferences)?;
                }
            }
        }
        Ok(diagnostics)
    }

    /// The startup steps of [`App::project`]: the backend is observed first,
    /// because the selection needs the outputs and the workspace count.
    fn project_start(&mut self) -> Result<(), AppError> {
        // The policy must precede the selection: its `SelectLayout(first)`
        // writes the per-layout options memory, which `LayoutMemory` selects.
        self.sync_layout_memory()?;
        // The first observation can leave the initial workspace before apply_config
        // selects the layout. Give that workspace the saved fallback, too.
        if self.state.policy.layout_memory == LayoutMemory::PerWorkspace
            && let Some(layout) = self.store.config.active_layout()
        {
            self.state.slot_mut(None).pick(layout);
        }
        self.observe_backend()?;
        let can_tile = self.may_tile();
        let initial = initial_layout(&self.store.config);
        apply_config(&mut self.state, &self.store.config, initial, can_tile)?;
        self.restore_output_layouts();
        self.seed_workspace_layouts()?;
        self.follow_saved_arrangement(true)?;
        self.refresh_custom_layouts();
        self.resume_custom_layouts();
        // The windows follow the layouts stored for the areas, not the selection before them.
        self.retile_under_window_limit(RelayoutCause::Start)
    }

    /// The preference-change steps of [`App::project`]: the policy follows
    /// the file. The layout in use, the main pane the
    /// user set at runtime and the runtime tiling switch stay as they are.
    pub(in crate::wiring) fn project_preferences(&mut self) -> Result<(), AppError> {
        let settings = self
            .store
            .config
            .project()
            .map_err(|error| AppError::config_error(&error))?;
        let mut policy = settings_policy(&self.state.policy, &settings)?;
        policy.tiling_enabled = self.state.policy.tiling_enabled;
        if policy != *self.state.policy {
            self.state.policy = std::sync::Arc::new(policy);
        }
        self.state.presets = settings.presets;
        Ok(())
    }

    /// Projects the configuration in effect onto the session: window rules,
    /// layout memory, layouts, per-output and per-workspace layouts and the
    /// custom layouts. It reads no file and registers no shortcut, so a reload
    /// and a profile switch share it; the caller retiles.
    pub(in crate::wiring) fn project_configuration(
        &mut self,
    ) -> Result<Vec<ConfigDiagnostic>, AppError> {
        self.state.reconcile_rules(&self.store.rule_set());
        // Every step below reads or writes what the user has; the profile comes on top at the end.
        // A script picked over the profile comes back from the file, with an edit of the file.
        let picked = self
            .state
            .effective(self.state.command_output())
            .is_over_profile();
        let chosen = self.state.end_profile_layouts();
        let diagnostics = self.warn_unsupported_selectors();
        let was_global = self.state.policy.layout_memory == LayoutMemory::Global;
        self.sync_layout_memory()?;
        // Turning the memory on is the same no-jump transition as in the
        // preferences window: the workspace keeps what it shows, whatever
        // older entry the file has.
        let shared = self.state.effective(None);
        let kept = (was_global && self.state.policy.layout_memory == LayoutMemory::PerWorkspace)
            .then_some((shared.layout(), shared.options));
        // Selecting the first configured layout rewrites the focused output's
        // entry; the persisted per-output layouts then win again — unless the
        // preference keeps them away. Restoring even when the projection
        // fails keeps them in the core state.
        // The file can change which output the layout commands act on: the choice goes back
        // to the output it was read from.
        let output = self.state.command_output();
        let stored_custom_key = self.stored_custom_key(output);
        // One layout for every output is in force before the selection, so the selection
        // reaches it. A layout per output follows the seeding, which fills what an output lacks.
        if self.saved_arrangement() == ArrangementMode::Shared {
            self.follow_saved_arrangement(true)?;
        }
        let projected = self.project_config();
        self.restore_output_layouts();
        self.refresh_layout_suggestions();
        projected?;
        if let Some((layout, options)) = kept {
            self.keep_workspace_layout(layout, options)?;
        } else {
            // Otherwise the file decides, as at startup: the active workspace's
            // entry beats `layouts[0]`, which only applies without one. A no-op
            // while the memory is off.
            self.seed_workspace_layouts()?;
        }
        self.follow_saved_arrangement(kept.is_none())?;
        self.refresh_custom_layouts();
        let from_file = self.restore_layouts_on_launch() || self.per_workspace_layouts_enabled();
        let covered = picked || self.state.effective(output).shows_profile_layout();
        if !(from_file && covered)
            && let Some(key) = stored_custom_key
            && self.layouts.has_script(&key)
        {
            // The choice survives the selection above, suspended or not, and beneath the layout
            // of a profile.
            let entry = self.state.slot_mut(output);
            let user = entry.user();
            let user = tessera_core::model::SlotLayout::new(user.layout(), Some(key), user.options);
            *entry = entry.clone().with_user(user);
            self.persist_output_layouts();
            self.persist_workspace_layouts();
        }
        if self.store.overlay().is_some() {
            self.state.keep_over_profile(&chosen);
        }
        self.show_profile_layouts()?;
        if self
            .require(crate::extensions::Feature::CUSTOM_LAYOUTS)
            .is_ok()
        {
            self.resume_custom_layouts();
        }
        Ok(diagnostics)
    }

    /// Restores the configured layout selection and tiles every output again
    /// (`PreferencesChange::ResetLayouts`, once the prompt was confirmed) from the
    /// file as it is on disk now, read the way a reload reads it. An unreadable or
    /// invalid file is the error and leaves the running state as it was. The reset itself
    /// writes nothing: only a save that is still open goes into the file first. When that save
    /// fails and holds more than layouts, its error is the answer, because the reread would drop
    /// the other settings.
    pub(in crate::wiring) fn reset_layouts(&mut self) -> Result<(), AppError> {
        let now = self.clock.now();
        if let Err(error) = self.store.flush_scheduled_save(now, true) {
            if self.store.a_setting_is_open() {
                self.store.retry_save(now);
                return Err(error);
            }
            // The reset takes the open layouts back; they stay open if the file does not load.
            self.store.schedule_save(now);
        }
        // The file's read warnings go where a reload sends them.
        for diagnostic in self.store.reload()? {
            report_diagnostic(&self.localizer, &diagnostic);
        }
        self.project(ProjectionCause::ResetLayouts).map(drop)
    }

    /// Projects the persisted configuration onto the core state.
    ///
    /// Below the minimum operation set the session runs in diagnostic mode:
    /// the file may ask for tiling, but the backend cannot place windows, so
    /// startup, reload and layout reset all leave it off.
    ///
    /// The selection may not be the layout an output keeps, so it plans no frame: the relayout
    /// that ends the projection does. The first layout of a profile's own cycle shows over it,
    /// with the remembered workspace layout beneath it.
    pub(super) fn project_config(&mut self) -> Result<(), AppError> {
        // Go through the reducer so the restored selection and an interactive
        // one share a single mutation path.
        let can_tile = self.may_tile();
        let initial = initial_layout(&self.store.profile_base());
        apply_config(&mut self.state, &self.store.config, initial, can_tile)?;
        if let Some(layout) = self.store.profile_cycle_layout()
            && let Ok(scope) = self.state.resolve_scope(None)
        {
            let entry = self.state.slot_mut(scope.slot.output);
            *entry = entry.clone().with_profile_layout(layout);
        }
        Ok(())
    }

    /// Puts the active workspace back on `layout` and `options` after a
    /// projection of the configuration replaced them.
    ///
    /// It goes through the reducer without the command path's side effects: no
    /// custom-layout reset and no persistence, because nothing the user chose
    /// changed.
    fn keep_workspace_layout(
        &mut self,
        layout: tessera_core::layout::LayoutId,
        options: tessera_core::layout::LayoutOptions,
    ) -> Result<(), AppError> {
        let current = self.state.effective(None);
        if current.layout() == layout && current.options == options {
            return Ok(());
        }
        let slot = self.state.layout_slot(None);
        let entry = tessera_core::model::SlotLayout::new(
            layout,
            current.custom_key().map(str::to_owned),
            options,
        );
        self.apply(Command::RestoreSlot {
            workspace: slot.workspace,
            output: slot.output,
            entry,
        })
    }
}
