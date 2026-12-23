// SPDX-License-Identifier: GPL-3.0-or-later
//! Commands, saves and reloads: what changes the session after it is loaded.

use super::*;
use tessera_core::footprint::{ClearsCustom, RelayoutReason};
use tessera_core::gate::GateDecision;
use tessera_ui::preferences::window_code;

impl App {
    /// Applies one core command, keeping its effects for the reconciler.
    pub(crate) fn apply(&mut self, command: Command) -> Result<(), AppError> {
        self.apply_classified(command)
            .map_err(EffectFailure::into_app_error)
    }

    /// Refuses `command`, before any effect, when this build or the licence does not run it.
    pub(crate) fn admit(&self, command: &Command) -> Result<(), AppError> {
        if self.extensions.lacks_handler(command) {
            return Err(AppError::new(crate::message_ids::COMMAND_UNAVAILABLE));
        }
        // The handler asks the licence about the commands it sells, then the gate decides.
        if let Some(handler) = self.extensions.handler(command) {
            handler.admit(self.extensions.license(), &self.access, command)?;
        }
        if let GateDecision::Refused(refusal) = self.extensions.decide(command) {
            return Err(AppError::gate_refused(refusal));
        }
        Ok(())
    }

    /// What `command` would do to `state`, a copy of the session, by the route [`Self::apply`] takes.
    pub(crate) fn run_command(
        &self,
        state: &mut Session,
        command: Command,
    ) -> Result<Vec<Effect>, CoreError> {
        let applied = self.extensions.run_command(state, command)?;
        Ok(applied.effects)
    }

    /// Applies `commands` and then the custom layout `custom`, all of them or none: a failure
    /// puts the session and its queued effects back.
    pub(crate) fn apply_control_commands(
        &mut self,
        commands: Vec<Command>,
        custom: Option<&str>,
    ) -> Result<(), tessera_core::mcp::RejectCode> {
        use tessera_core::mcp::RejectCode;
        let before = self.state.clone();
        let queued = self.effects.clone();
        let result = commands
            .into_iter()
            .try_for_each(|command| self.apply(command).map_err(|_| RejectCode::BackendFailed))
            .and_then(|()| match custom {
                Some(key) => self
                    .choose_custom_layout(key)
                    .map_err(|_| RejectCode::Layout),
                None => Ok(()),
            });
        if result.is_err() {
            self.state = before;
            self.effects = queued;
        }
        result
    }

    fn apply_classified(&mut self, command: Command) -> Result<(), EffectFailure> {
        self.observe_pointer_output();
        let target = match &command {
            Command::OnOutput { output, .. } => Some(*output),
            _ => self.state.command_output(),
        };
        self.admit(&command).map_err(EffectFailure::Transient)?;
        let footprint = tessera_core::footprint::footprint(&command);

        // A session that cannot place windows keeps tiling off: turning it on
        // would claim an arrangement nothing carries out. Every input (tray,
        // shortcut, Preferences, MCP) reaches the reducer through here.
        if self.state.turns_tiling_on(&command)
            && let Some(&operation) = self.missing_tiling_operations().first()
        {
            let capabilities = self.backend.capabilities();
            let reason = capabilities.unavailable_reason(operation);
            return Err(EffectFailure::Transient(AppError::missing_operation(
                operation, reason,
            )));
        }

        let clears_custom = match footprint.clears_custom_layout {
            ClearsCustom::Never => false,
            ClearsCustom::Always => true,
            ClearsCustom::WhenWorkspaceActive(workspace) => workspace == self.state.workspace,
        };

        let cause = footprint.relayout.map(|reason| match reason {
            RelayoutReason::WorkspaceChanged => RelayoutCause::WorkspaceChanged,
            RelayoutReason::WorkspaceLayout => RelayoutCause::WorkspaceLayout,
        });
        let retiled = match &command {
            Command::SetWindowFloating { window, .. }
            | Command::SwapWindows { left: window, .. } => Some(*window),
            Command::ToggleFloat
            | Command::Swap(_)
            | Command::SwapMain
            | Command::SwapFocused { .. }
            | Command::SwapCardinal(_)
            | Command::FlipBspSplit => self.state.active_window(),
            _ => None,
        };
        let restoring = matches!(
            command,
            Command::RestoreSlot { .. } | Command::RestoreSlotOptions { .. }
        );
        let before = self.state.policy.clone();
        let ran = self.extensions.run_command(&mut self.state, command);
        if let Err(CoreError::Layout(error)) = &ran
            && error.is_refusal()
            && let Some(output) = retiled
                .and_then(|window| self.state.window(window))
                .map(Window::output)
                .or(target)
        {
            self.announce_windows_do_not_fit(output);
        }
        let effects = ran.map_err(|error| {
            let app_error = AppError::command(&error);
            match error {
                // The windows do not fit what the user asked for: the state is unchanged.
                CoreError::Layout(error) if error.is_refusal() => {
                    EffectFailure::Transient(app_error)
                }
                // Stale or absent target: the window/output vanished or nothing is focused.
                CoreError::UnknownWindow(_)
                | CoreError::UnknownOutput(_)
                | CoreError::NoActiveWindow
                | CoreError::NoTiledWindows
                // A press with no neighbour in that direction; same user-facing id as NoTiledWindows.
                | CoreError::NoWindowInDirection(_)
                // `decrease-main` while already at one pane: a press that cannot act.
                | CoreError::InvalidMainPaneCount
                | CoreError::UnknownPreset
                | CoreError::InvalidPresetName
                // An extension command no handler of this build runs.
                | CoreError::Unhandled
                // `throw-space-N` / `focus-screen-N` beyond what the desktop has: the user's pick, not the backend's fault.
                | CoreError::InvalidWorkspace(_)
                | CoreError::InvalidScreenIndex(_)
                // Hotplug or desktop without workspaces: the session state, not a failing backend.
                | CoreError::NoOutputs
                | CoreError::WorkspaceTopologyUnavailable => EffectFailure::Transient(app_error),
                // Configuration invariants (set_configured_layouts / set_resize_step reject these): reaching them is a bug.
                CoreError::EmptyConfiguredLayouts | CoreError::InvalidResizeStep => {
                    EffectFailure::Fatal(app_error)
                }
                // The layout engine refused a geometry: the frames cannot be trusted.
                CoreError::Layout(_) => EffectFailure::Fatal(app_error),
            }
        })?;
        let clears_custom = clears_custom
            && !effects
                .effects
                .iter()
                .any(|effect| matches!(effect, Effect::LeaveUntouched { .. }));
        self.queue_command_effects(effects.effects, cause);
        // Configuration projection must not write a partially restored workspace back.
        if restoring {
            return Ok(());
        }
        let changed = effects.changed;
        if changed.policy {
            let policy = self.state.policy.clone();
            if before.arrangement != policy.arrangement {
                self.restore_monitors_after(before.arrangement)
                    .map_err(EffectFailure::Transient)?;
                self.resume_custom_layouts();
                self.persist_arrangement();
            }
            if before.window_max_count != policy.window_max_count {
                self.store.config.window_max_count =
                    u32::try_from(policy.window_max_count).unwrap_or(u32::MAX);
                self.schedule_save();
            }
            if before.tiling_enabled != policy.tiling_enabled {
                self.store.config.tiling_enabled = policy.tiling_enabled;
                let saved = self.save();
                self.report_failed_save(saved);
            }
            if (before.focus_follows_mouse != policy.focus_follows_mouse
                || before.new_windows_to_main != policy.new_windows_to_main)
                && self.store.config.preferences().is_ok()
            {
                let saved = self
                    .store
                    .edit_prefs(|prefs| {
                        if before.focus_follows_mouse != policy.focus_follows_mouse {
                            prefs.focus_follows_mouse = policy.focus_follows_mouse;
                        }
                        if before.new_windows_to_main != policy.new_windows_to_main {
                            prefs.new_windows_to_main = policy.new_windows_to_main;
                        }
                    })
                    .and_then(|()| self.save());
                self.report_failed_save(saved);
            }
        }
        let mut workspaces = changed.workspaces;
        // A successful pick also replaces a different choice remembered only in the file.
        // A refused command must leave the running script and the file alone.
        if clears_custom {
            self.clear_custom_layout(target);
            workspaces.insert(self.state.workspace);
        }
        if clears_custom || (changed.layouts && workspaces.contains(&self.state.workspace)) {
            self.persist_output_layouts();
        }
        if clears_custom && footprint.clears_custom_layout == ClearsCustom::Always {
            self.mark_layout_choice(target);
        }
        for workspace in workspaces {
            self.persist_workspace_layout(workspace);
        }
        if changed.presets {
            self.store.config.set_presets(&self.state.presets);
            self.schedule_save();
        }
        Ok(())
    }

    /// Writes the configuration back atomically ([`ConfigStore::save`]). The session keeps a
    /// change that could not be written, so the save is tried again.
    pub fn save(&mut self) -> Result<(), AppError> {
        self.store.save_or_retry(self.clock.now())
    }

    /// Saves a change of the settings window. `Ok` means that the session keeps the change, so the
    /// caller gives it to the windows; `apply_change` then answers with a failed save. An error is
    /// a change that no file can hold.
    pub(in crate::wiring) fn save_or_keep(&mut self) -> Result<(), AppError> {
        self.store.unsaved = None;
        let saved = self.save();
        if self.store.unsaved.is_some() {
            return Ok(());
        }
        saved
    }

    /// Mutates and validates the preferences, and saves them ([`Self::save_or_keep`]).
    pub(in crate::wiring) fn update_prefs(
        &mut self,
        mutate: impl FnOnce(&mut tessera_settings::Preferences),
    ) -> Result<(), AppError> {
        self.store.edit_prefs(mutate)?;
        self.save_or_keep()
    }

    /// Writes the layouts the session remembers at most once per
    /// `SAVE_DELAY`: the first change since the last write schedules the
    /// save, later ones join it. Key repeat on `ExpandMain` or a mouse drag
    /// would otherwise write and sync the whole file on every step, on the
    /// UI thread. [`App::next_deadline`] wakes the loop for it.
    pub(in crate::wiring) fn schedule_save(&mut self) {
        self.store.schedule_save(self.clock.now());
    }

    /// Writes a scheduled save whose time came, or any scheduled save when
    /// `now` is true (shutdown, reload); see
    /// [`ConfigStore::flush_scheduled_save`].
    pub(in crate::wiring) fn flush_scheduled_save(&mut self, now: bool) {
        let saved = self.store.flush_scheduled_save(self.clock.now(), now);
        if saved.is_err() {
            self.store.retry_save(self.clock.now());
        }
        self.report_failed_save(saved);
    }

    /// Applies one command and executes every effect it produced.
    ///
    /// Keyboard, D-Bus action, tray and [`Input::Command`] input reach it
    /// through [`App::handle`], so all of them share the reducer and the
    /// effect executor.
    pub(crate) fn execute(&mut self, command: Command) -> Result<(), AppError> {
        self.apply(command)?;
        self.flush_effects()
    }

    /// Translates an action id (`relaunch-controller`, `command1`,
    /// `throw-space-2`, ...) and executes it. Unknown ids are refused.
    ///
    /// `select-custom-<key>` activates a discovered custom layout; it is not a
    /// native command, so it is handled before the command table. The
    /// `scope-focused-*` actions resolve the focused output here, because the
    /// action table alone has no session to read it from.
    pub(crate) fn execute_action(&mut self, id: &str) -> Result<(), AppError> {
        if let Some(key) = id.strip_prefix(CUSTOM_LAYOUT_ACTION_PREFIX) {
            return self.select_custom_layout(key);
        }
        let command = self.action_command(id)?;
        self.execute(command)
    }

    pub(in crate::wiring) fn execute_event_action(
        &mut self,
        id: &str,
    ) -> Result<(), EffectFailure> {
        let command = self.action_command(id).map_err(EffectFailure::Fatal)?;
        let switched = command.clone();
        let queued = self.effects.len();
        if let Err(error) = self.apply_classified(command) {
            if let EffectFailure::Transient(reason) = &error
                && reason.message_id() == tessera_i18n::ids::ERROR_APP_COMMAND_NO_WINDOW
            {
                // The core has one answer for "no focus" and "no window in the scratchpad".
                let notice = if switched == Command::ToggleScratchpad {
                    HudNotice::new(HudMessage::ScratchpadEmpty, &self.localizer)
                } else {
                    reason.render(&self.localizer).into()
                };
                self.push_feedback(notice);
            }
            return Err(error);
        }
        if only_left_alone(&self.effects[queued..]) {
            self.push_feedback(HudNotice::new(
                HudMessage::MonitorOutsideScope,
                &self.localizer,
            ));
        }
        let flushed = self.flush_effects_classified();
        let scratchpad = match switched {
            Command::AssignScratchpad => self.state.scratchpad_window.map(|window| {
                self.window_app_label(window)
                    .unwrap_or_else(|| window_code(window))
            }),
            _ => None,
        };
        let card = scratchpad
            .as_deref()
            .map(|app| HudMessage::ScratchpadAssigned { app })
            .or_else(|| shortcut_card(&switched, &self.state));
        if let Some(message) = card {
            let notice = HudNotice::new(message, &self.localizer);
            if matches!(message, HudMessage::PresentationModeChanged(_)) {
                // Its own card is the one that presentation mode does not silence.
                self.feedback.push(notice);
            } else {
                self.push_feedback(notice);
            }
        }
        flushed
    }

    /// Resolves an action id to its command.
    fn action_command(&self, id: &str) -> Result<Command, AppError> {
        let focused_output = self.state.focused_output();
        tessera_core::actions::action_command_for(id, focused_output)
            .ok_or_else(|| AppError::with_detail(message_ids::USAGE, id))
    }

    /// Re-reads the configuration without ending the session (`SIGHUP`).
    ///
    /// An unreadable or invalid file leaves the running configuration and the
    /// tiled windows untouched and returns the error for the caller to report.
    /// A binding that loads but cannot be registered is another matter: the
    /// new file is already in force, so, as at the start, the failure is
    /// reported and the reload goes on with the observation and the layout
    /// pass, and returns the file's diagnostics.
    ///
    /// The remembered per-output layouts obey the
    /// `restore-layouts-on-launch` preference here too: the file carries both
    /// the preference and the remembered layouts, so a reload must not bring
    /// back what the user asked not to restore.
    pub(crate) fn reload_config(&mut self) -> Result<Vec<ConfigDiagnostic>, AppError> {
        self.reload_license();
        // A layout change still waiting for its save goes into the file first,
        // or the reload would bring back the older entry.
        self.flush_scheduled_save(true);
        let mut diagnostics = self.store.reload()?;
        let mut commands = Vec::new();
        let (mut ctx, components) = self.components(&mut commands);
        for component in components {
            component.on_config_changed(&mut ctx);
        }
        diagnostics.extend(self.project(ProjectionCause::Reload)?);
        self.process_requests.insert(ProcessRequest::FollowLanguage);
        Ok(diagnostics)
    }

    /// Puts every active window back at the frame it had when it first
    /// appeared, so shutting down leaves the desktop as it was found.
    ///
    /// The initial frames become the conciliator's plan and one
    /// reconciliation round sends them, against a fresh inventory read: a
    /// window already back at its frame gets no request. A window that
    /// vanished meanwhile is skipped; any other backend failure is returned
    /// for the caller to report.
    ///
    /// Each frame is expressed in the extents its window has *now* (see
    /// `InitialFrame::under`), so a window whose decorations changed since
    /// it was first seen goes back to the client it had.
    pub(in crate::wiring) fn restore_initial_geometry(&mut self) -> Result<(), AppError> {
        // No inventory (display asleep): nothing to restore, as in `observe_backend`.
        let snapshot = match self.backend.snapshot() {
            Ok(snapshot) => snapshot,
            Err(tessera_backend::BackendError::NoInventory) => return Ok(()),
            Err(error) => return Err(AppError::backend_operation(error)),
        };
        let initial: Vec<Placement> = self
            .state
            .windows
            .values()
            .filter_map(|window| {
                let first = window.model.initial?;
                let first = super::InitialFrame {
                    frame: first.frame,
                    extents: first.extents.map(|e| tessera_backend::FrameExtents {
                        top: e.top,
                        right: e.right,
                        bottom: e.bottom,
                        left: e.left,
                    }),
                };
                let now = snapshot.window(window.id()).and_then(|info| info.extents);
                Some(Placement {
                    window: window.id(),
                    frame: first.under(now),
                })
            })
            .collect();
        self.capture(&snapshot);
        self.frames.conciliator.plan_frames(&initial);
        self.reconcile_now().map_err(EffectFailure::into_app_error)
    }
}

/// Whether a command changed nothing because its monitor is outside the tiling scope.
fn only_left_alone(effects: &[Effect]) -> bool {
    !effects.is_empty()
        && effects
            .iter()
            .all(|effect| matches!(effect, Effect::LeaveUntouched { .. }))
}

/// The new state of what `command` switches, for the card of its shortcut. The tray and the
/// Preferences window show that state themselves, so only a shortcut asks.
fn shortcut_card(command: &Command, state: &Session) -> Option<HudMessage<'static>> {
    match command {
        Command::ToggleTiling | Command::EnableTiling | Command::DisableTiling => {
            Some(HudMessage::TilingSwitched(state.policy.tiling_enabled))
        }
        Command::ToggleNewWindowsToMain => Some(HudMessage::NewWindowsToMainChanged(
            state.policy.new_windows_to_main,
        )),
        Command::IncreaseWindowMaxCount | Command::DecreaseWindowMaxCount => Some(
            HudMessage::WindowMaximumChanged(state.policy.window_max_count),
        ),
        Command::TogglePresentationMode => {
            Some(HudMessage::PresentationModeChanged(state.presentation_mode))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
