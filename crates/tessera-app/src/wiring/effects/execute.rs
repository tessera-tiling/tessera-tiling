// SPDX-License-Identifier: GPL-3.0-or-later
//! Running the queued effects against the backend facets.

use super::*;
use tessera_ui::hud::Reorganized;

impl App {
    /// Executes the effects produced since the previous drain against the
    /// backend facets.
    ///
    /// Effects a facet cannot perform surface as an explicit error; none is
    /// reported as success.
    pub(crate) fn flush_effects(&mut self) -> Result<(), AppError> {
        self.flush_effects_at(self.clock.now())
    }

    /// `flush_effects` judging every conciliator deadline against `now`, so a drain that
    /// already read the clock decides the tick and the flush with the same instant.
    pub(in crate::wiring) fn flush_effects_at(&mut self, now: Instant) -> Result<(), AppError> {
        self.flush_effects_classified_at(now)
            .map_err(EffectFailure::into_app_error)
    }

    /// Every flush ends with one conciliation step, so the frames the
    /// effects planned and the orders they gave are requested here. The
    /// conciliation itself may queue effects (the overflow retile after a
    /// give-up or a synchronous clamp): they run in a second round, so the
    /// window that did not fit is settled in this same drain instead of
    /// waiting for the next wake.
    pub(in crate::wiring) fn flush_effects_classified(&mut self) -> Result<(), EffectFailure> {
        self.flush_effects_classified_at(self.clock.now())
    }

    fn flush_effects_classified_at(&mut self, now: Instant) -> Result<(), EffectFailure> {
        if self.state.validity.resync_required() {
            // The frames wait for a validated snapshot; what needs no window still runs.
            let restoring = self
                .effects
                .iter()
                .any(|e| matches!(e, Effect::RestoreWindowPositions));
            let queued = self.effects.len();
            self.effects.retain(|effect| !effect.needs_windows());
            let dropped = self.effects.len() < queued;
            let ran = self.drain_effects_at(now);
            // A command the user gave must say so, or nothing would tell why no window moved.
            // It comes last: a card of the command itself must not cover it.
            if restoring {
                self.push_feedback(self.restore_notice(None));
            } else if dropped {
                let notice = self
                    .localizer
                    .text(crate::error::message_ids::EFFECTS_DROPPED_SESSION_RESYNC);
                tracing::warn!("{notice}");
                self.push_feedback(notice);
            }
            return ran;
        }
        self.run_effects_at(now)?;
        self.conciliate(now)?;
        if self.effects.is_empty() {
            return Ok(());
        }
        self.run_effects_at(now)?;
        self.conciliate(now)
    }

    /// Executes the queued effects without the conciliation step: a tick
    /// that read no inventory has no new observation to reconcile against.
    pub(in crate::wiring) fn run_effects(&mut self) -> Result<(), EffectFailure> {
        self.run_effects_at(self.clock.now())
    }

    /// `run_effects` judging the orders an effect sends against `now`.
    fn run_effects_at(&mut self, now: Instant) -> Result<(), EffectFailure> {
        // Decorations follow the tiling the reducer settled.
        self.apply_window_decorations();
        self.drain_effects_at(now)
    }

    fn drain_effects_at(&mut self, now: Instant) -> Result<(), EffectFailure> {
        // Effects may queue follow-up effects (re-evaluation, custom layouts),
        // so drain until the queue settles.
        while !self.effects.is_empty() {
            let mut batch = self.drain_effects().into_iter();
            while let Some(effect) = batch.next() {
                self.attempted_effects
                    .set(self.attempted_effects.get().wrapping_add(1));
                if let Err(error) = self.execute_effect(effect, now) {
                    match error {
                        EffectFailure::Transient(error) => {
                            tracing::warn!(
                                %error,
                                "{}",
                                self.localizer.text(LOG_EFFECTS_TRANSIENT_TILING_FAILED)
                            );
                            continue;
                        }
                        EffectFailure::Fatal(error) => {
                            self.effects.extend(batch);
                            return Err(EffectFailure::Fatal(error));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn execute_effect(&mut self, effect: Effect, now: Instant) -> Result<(), EffectFailure> {
        if self.monitors.held()
            && matches!(
                effect,
                Effect::Retile { .. }
                    | Effect::ApplyFrames { .. }
                    | Effect::MinimizeWindow { .. }
                    | Effect::MoveWindowToOutput { .. }
            )
        {
            self.frames.owe(RelayoutCause::OutputGeometry);
            return Ok(());
        }
        match effect {
            Effect::ApplyFrames { output, placements } => {
                let scratchpad = placements.len() == 1
                    && self.state.scratchpad_window == Some(placements[0].window)
                    && self.state.scratchpad_visible;
                let stale = !scratchpad && self.readmit_windows(output);
                self.record_membership();
                if scratchpad {
                    let placement = placements[0];
                    self.record_move(placement.window);
                    self.frames
                        .conciliator
                        .withdraw(placement.window, tessera_core::conciliation::Order::Iconify);
                    self.frames
                        .conciliator
                        .order_frame(placement.window, placement.frame);
                } else if stale || self.custom_layout_of(Some(output)).is_some() {
                    // A native placement list is stale while a JavaScript layout
                    // owns the arrangement: ask the layout for the geometry
                    // instead of overwriting its frames.
                    if let Some(placements) = self.output_placements(output)? {
                        self.plan_output_frames(output, placements, None)?;
                    }
                } else {
                    self.plan_output_frames(output, placements, None)?;
                }
            }
            Effect::Retile { output } => {
                self.readmit_windows(output);
                self.record_membership();
                if let Some(placements) = self.output_placements(output)? {
                    self.plan_output_frames(output, placements, None)?;
                }
            }
            Effect::FocusWindow { window } => self.focus_window_effect(window)?,
            // Focus a real window on the selected output. A backend cannot
            // focus an empty output's root surface, so that case stays explicit.
            Effect::FocusOutput { output } => {
                let active = self.state.active_window();
                let target = self
                    .state
                    .windows
                    .values()
                    .find(|window| window.output() == output && Some(window.id()) == active)
                    .or_else(|| {
                        self.state
                            .windows
                            .values()
                            .find(|window| window.output() == output)
                    })
                    .map(Window::id)
                    .ok_or_else(|| {
                        EffectFailure::Fatal(AppError::new(message_ids::OUTPUT_WITHOUT_WINDOW))
                    })?;
                self.focus_window_effect(target)?;
            }
            Effect::MoveWindowToOutput { window, output } => {
                self.move_window_to_output(window, output, now)?;
            }
            Effect::SetWindowWorkspace { window, workspace } => {
                self.throw_to_workspace(window, workspace, now)?;
            }
            Effect::SetWindowSticky { window, sticky } => {
                let outcome = self
                    .backend
                    .window_sticky()
                    .and_then(|facet| facet.set_window_sticky(window, sticky));
                applied_or_unsupported(outcome, BackendOperation::WindowSticky)?;
            }
            Effect::ActivateWorkspace { workspace } => {
                let activated = self
                    .backend
                    .workspace_activation()
                    .and_then(|facet| facet.activate(BackendWorkspaceId::new(workspace.raw())));
                applied_or_unsupported(activated, BackendOperation::WorkspaceActivate)?;
            }
            // The core states the delay; the session owns the clock. The
            // return waits for the destination space, and is cancelled when
            // the user leaves it on their own.
            Effect::ActivateWorkspaceAfter {
                workspace,
                waiting_on,
                delay,
            } => {
                self.schedule_workspace_return(workspace, waiting_on, delay);
            }
            // Hover events consult the toggle in `state.policy`, already set by the core;
            // the shortcut also persists it, as the Mouse page does, so a restart and the
            // page read the same value. A failed write keeps the toggle and is reported.
            Effect::SetFocusFollowsMouse { enabled } => {
                self.push_feedback(HudNotice::new(
                    HudMessage::FocusFollowsMouseChanged(enabled),
                    &self.localizer,
                ));
            }
            Effect::SetTilingEnabled { .. } | Effect::SetNewWindowsToMain { .. } => {}
            // The relaunch leaves the loop without the shutdown, so a scheduled
            // save is written here.
            Effect::Relaunch => {
                self.flush_scheduled_save(true);
                self.process_requests.insert(ProcessRequest::Relaunch);
            }
            Effect::RestoreWindowPositions => {
                let before = self.feedback.len();
                let outcome = self
                    .restore_initial_geometry(false)
                    .map_err(EffectFailure::Fatal)?;
                let mut notice = self.restore_notice(outcome);
                for refusal in self.feedback.drain(before..) {
                    notice = notice.with_line(&refusal.text);
                }
                self.push_feedback(notice);
            }
            Effect::ReevaluateWindows if !self.state.policy.tiling_enabled => {
                self.push_feedback(
                    self.localizer
                        .text(tessera_i18n::ids::UI_SHELL_TILING_PAUSED),
                );
            }
            Effect::ReevaluateWindows => {
                let outcome = self.reorganize_windows(now)?;
                self.push_feedback(HudNotice::reorganized(&outcome, &self.localizer));
            }
            Effect::ForwardToCustomLayout {
                command,
                output,
                workspace,
            } => self.forward_to_custom_layout(command, output, workspace)?,
            Effect::ShowLayoutHud => {
                self.push_feedback(self.layout_notice(
                    self.state.effective(self.state.command_output()).layout(),
                    &self.localizer,
                ));
            }
            Effect::MinimizeWindow { window } => {
                if self.state.scratchpad_window == Some(window) {
                    self.frames.minimize_scratchpad(window);
                } else {
                    self.frames.minimize_over_limit(window);
                }
            }
            Effect::SaveFocusedWindowRule { window } => {
                self.save_rule_for_window(window);
            }
            Effect::LeaveUntouched { .. } | Effect::KeepCrowded { .. } => {}
        }

        Ok(())
    }

    /// Reads the windows again and arranges every output in scope, as the user asked, and
    /// tells what came of it once the frames are requested.
    fn reorganize_windows(&mut self, now: Instant) -> Result<Reorganized, EffectFailure> {
        self.observe_backend()?;
        // The user asked for it: frames given up on get a fresh budget.
        self.frames.conciliator.renew_frames();
        let before = self.windows_without_room();
        for output in self.state.tiled_outputs() {
            let native = self.custom_layout_of(Some(output)).is_none();
            // An output whose layout cannot run would end the pass for the ones after it.
            let runs = !matches!(
                self.state.placements_for_output(output),
                Err(CoreError::Layout(error)) if !error.is_refusal()
            );
            if runs || !native {
                if native {
                    // The result names a monitor that stays refused: no second notice does.
                    // A layout that runs clears the mark.
                    self.overflow.note_stuck(output, true);
                }
                self.push_retile(output, RelayoutCause::ReevaluateWindows);
            }
        }
        self.run_effects_at(now)?;
        self.conciliate(now)?;

        let requested = self
            .frames
            .reconciliation()
            .corrections
            .iter()
            .any(|correction| matches!(correction, Correction::RequestFrame { .. }));
        let waiting = self.windows_without_room();
        let mut outcome = Reorganized::default();
        for output in self.state.tiled_outputs() {
            let native = self.custom_layout_of(Some(output)).is_none();
            match self.state.placements_for_output(output) {
                Err(CoreError::Layout(error)) if native => {
                    let names = self.translator.output_names();
                    let name = names.get(&output).cloned().unwrap_or_default();
                    let reason = self.localizer.text(tessera_i18n::layout_error_id(&error));
                    outcome.blocked.push((name, reason));
                }
                _ => outcome.tiled += self.state.tiled_window_ids(output).len(),
            }
        }
        let returned = before.iter().filter(|window| !waiting.contains(window));
        outcome.returned = returned.map(|window| self.window_label(*window)).collect();
        outcome.waiting = waiting
            .iter()
            .map(|window| self.window_label(*window))
            .collect();
        // A custom layout answers later: what it moves is not known yet.
        let computes = !self.custom_layouts_in_use().is_empty();
        outcome.moved = requested || computes || !outcome.returned.is_empty();
        Ok(outcome)
    }

    /// The windows on the outputs in scope that float only because no layout had room.
    fn windows_without_room(&self) -> Vec<WindowId> {
        let outputs = self.state.tiled_outputs().into_iter();
        outputs
            .flat_map(|output| self.state.area_members(self.state.workspace, output))
            .filter(|window| {
                self.state
                    .window(*window)
                    .is_some_and(Window::waits_for_space)
            })
            .collect()
    }

    /// Moves a window the user threw to another workspace.
    ///
    /// The move is an order: the conciliator sends it, retries it and
    /// reports it as `WrongWorkspace` when the window manager never moves the
    /// window; once it lands, a later move by the user is
    /// adopted. Each throw is the user's explicit request, so throwing again
    /// after a given-up throw starts a fresh budget. It is reconciled at
    /// once, so the move still reaches the window manager before the
    /// activation of the destination that follows it. The thrown window left
    /// the active workspace, so that step plans no frame for it.
    fn throw_to_workspace(
        &mut self,
        window: WindowId,
        workspace: CoreWorkspaceId,
        now: Instant,
    ) -> Result<(), EffectFailure> {
        self.frames
            .conciliator
            .reissue(window, StateOrder::Workspace(workspace));
        self.conciliate(now)
    }

    /// Learns and persists a floating/workspace rule from `window`'s current state.
    fn save_rule_for_window(&mut self, window: WindowId) {
        let Some(snapshot) = self.state.window(window).cloned() else {
            return;
        };
        let class = snapshot.observed.identity.class.trim().to_owned();
        if class.is_empty() {
            self.push_feedback(HudNotice::new(HudMessage::RuleNotSaved, &self.localizer));
            return;
        }
        let is_floating = snapshot.is_floating();
        let is_sticky =
            self.state.effective_membership(&snapshot) == tessera_core::WindowMembership::All;
        let float_placement = if is_floating {
            snapshot.observed.frame.and_then(|frame| {
                self.state
                    .output_work_area(snapshot.output())
                    .and_then(|work_area| {
                        tessera_core::rules::FloatPlacement::from_frame(frame, work_area)
                    })
            })
        } else {
            None
        };
        if is_floating || is_sticky {
            let mut bundle = tessera_settings::FloatingBundle::new(class.clone());
            bundle.sticky = is_sticky;
            bundle.float_placement = float_placement;
            if let Some(existing) = self
                .store
                .config
                .floating
                .iter_mut()
                .find(|entry| entry.bundle_id.eq_ignore_ascii_case(&class))
            {
                existing.sticky = is_sticky;
                existing.float_placement = float_placement;
                existing.enabled = true;
            } else {
                self.store.config.floating.push(bundle);
            }
        }
        if !is_sticky {
            let workspace = snapshot
                .observed
                .membership
                .workspace_or(self.state.workspace)
                .raw();
            let mut assignments = self.store.config.window_workspaces();
            if let Some(existing) = assignments
                .iter_mut()
                .find(|entry| entry.id.eq_ignore_ascii_case(&class))
            {
                existing.workspace = workspace;
                existing.enabled = true;
            } else {
                assignments.push(tessera_core::rules::WorkspaceRule::new(class, workspace));
            }
            self.store.config.set_window_workspaces(&assignments);
        }
        let saved = self.save();
        if saved.is_ok()
            && let Some(app) = self.window_app_label(window)
        {
            self.push_feedback(HudNotice::new(
                HudMessage::RuleSaved { app: &app },
                &self.localizer,
            ));
        }
        self.report_failed_save(saved);
    }

    /// Reports a save a toggle could not make (`error-app-config-save`, as the
    /// Preferences window does) on the HUD and in the log. The toggle stays
    /// applied: the rest of its effects, the retile among them, still run.
    pub(in crate::wiring) fn report_failed_save(&mut self, saved: Result<(), AppError>) {
        if let Err(error) = saved {
            self.report_write_failure(&error);
        }
    }

    /// Keep the system reason in diagnostics, and notify once until a save succeeds.
    pub(in crate::wiring) fn report_write_failure(&mut self, error: &AppError) -> String {
        report(&self.localizer, error);
        let detail = if error.message_id() == message_ids::CONFIG_SAVE {
            error.detail().unwrap_or_default().to_owned()
        } else {
            error.render(&self.localizer)
        };
        self.record_preferences_change(tessera_ui::SessionChange::Values);
        let path = self.store.path().display().to_string();
        let reason = detail
            .strip_prefix(&path)
            .map_or(detail.as_str(), |s| s.trim_start_matches(": "));
        self.store.last_write_failure = Some(if reason.is_empty() {
            self.localizer.text(error.message_id())
        } else {
            reason.to_owned()
        });
        self.store.window_sizes_unsaved = false;
        self.problems.found(self.clock.now());
        detail
    }

    pub(in crate::wiring) fn push_feedback(&mut self, message: impl Into<HudNotice>) {
        if self.state.presentation_mode {
            return;
        }
        let message = message.into();
        if !self.feedback.contains(&message) {
            self.feedback.push(message);
        }
    }

    /// The card that announces `layout`: under its name, the area it applies
    /// to when `enables-layout-hud-on-space-change` is on (the active
    /// workspace, or the monitor layout commands act on where the backend lists no workspace),
    /// and the managed-window count when `enables-window-count-hud` is on.
    pub(crate) fn layout_notice(&self, layout: LayoutId, localizer: &Localizer) -> HudNotice {
        let state = &self.state;
        let place = if !state.policy.layout_hud_on_space_change {
            None
        } else if self
            .backend
            .capabilities()
            .is_available(BackendOperation::WorkspaceEnumerate)
        {
            let workspace = state.workspace.raw();
            Some(tessera_ui::preferences::workspace_display_name(
                localizer,
                workspace,
                self.translator
                    .workspace_names()
                    .get(workspace as usize)
                    .map(String::as_str),
            ))
        } else {
            state
                .command_output()
                .and_then(|output| self.translator.output_names().get(&output).cloned())
        };
        let windows = state
            .policy
            .window_count_hud
            .then(|| state.managed_window_count());
        HudNotice::layout_card(layout, place.as_deref(), windows, localizer)
    }

    /// Moves a window onto another output's work area.
    ///
    /// Tiled windows are placed again by the frame effects that follow; this
    /// step is what moves floating windows, which no tiled frame covers. The
    /// frame is a one-off order: the conciliator sends it now and keeps it
    /// until the window shows it or the budget is spent, so a floating
    /// window the user moves later is adopted.
    fn move_window_to_output(
        &mut self,
        window: WindowId,
        output: OutputId,
        now: Instant,
    ) -> Result<(), EffectFailure> {
        let Some(target) = self.state.output_work_area(output) else {
            return Err(EffectFailure::Fatal(AppError::with_detail(
                message_ids::COMMAND_UNKNOWN_OUTPUT,
                output.raw().to_string(),
            )));
        };
        let Some(frame) = self
            .state
            .window(window)
            .and_then(|window| window.observed.frame)
        else {
            return Ok(());
        };
        self.record_move(window);
        let sources = self
            .state
            .work_areas()
            .values()
            .copied()
            .collect::<Vec<_>>();

        self.frames
            .conciliator
            .order_frame(window, translate_frame(frame, &sources, target));
        self.reconcile_at(now)
    }

    /// [`applied_or_unsupported`] for an effect aimed at one window: a
    /// refusal (`Denied`: an elevated target, a hung window) is that
    /// window's, not the session's.
    pub(super) fn window_effect_outcome<T>(
        &mut self,
        result: Result<OperationResult<T>, BackendError>,
        operation: BackendOperation,
    ) -> Result<(), EffectFailure> {
        if let Ok(OperationResult::Denied { reason }) = &result {
            return Err(self.window_refused(operation, *reason));
        }
        applied_or_unsupported(result, operation)
    }

    /// A window refused the request. It is reported and the effect counts
    /// as not applied (the frame is never recorded as sent), but the tick
    /// and the backend failure streak are not ended by one stuck window.
    pub(super) fn window_refused(
        &mut self,
        operation: BackendOperation,
        reason: tessera_backend::DiagnosticCode,
    ) -> EffectFailure {
        let error = denied_error(operation, reason);
        report(&self.localizer, &error);
        self.push_feedback(error.render(&self.localizer));
        EffectFailure::Transient(error)
    }
}

#[cfg(test)]
mod tests {
    use crate::wiring::Clock;
    use crate::wiring::session_helpers::{
        IsolatedFactory, Script, scripted_session, session_with_config,
    };
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};
    use tessera_backend::WindowInfo;
    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;
    use tessera_core::{Effect, WorkspaceId};

    /// Counts its readings: a drain judged against one `now` reads none.
    struct CountingClock(Arc<AtomicUsize>, Instant);

    impl Clock for CountingClock {
        fn now(&self) -> Instant {
            self.0.fetch_add(1, Ordering::SeqCst);
            self.1
        }

        fn pause(&self, _: Duration) {}
    }

    #[test]
    fn a_throw_in_a_drain_is_judged_against_the_drains_now() {
        let (_dir, mut session) = session_with_config("");
        let now = Instant::now();
        let reads = Arc::new(AtomicUsize::new(0));
        session.set_clock(Box::new(CountingClock(Arc::clone(&reads), now)));
        session.effects.push(Effect::SetWindowWorkspace {
            window: WindowId::new(1),
            workspace: WorkspaceId::new(1),
        });

        session.flush_effects_at(now).unwrap();

        assert_eq!(reads.load(Ordering::SeqCst), 0, "the drain read the clock");
    }

    #[test]
    fn a_move_to_output_in_a_drain_is_judged_against_the_drains_now() {
        static SCRIPT: Script = Script::new();
        let frame = Rect::new(0, 0, 500, 700).unwrap();
        *SCRIPT.windows.lock().unwrap() = vec![WindowInfo {
            window: WindowId::new(1),
            frame,
            client: frame,
            extents: Some(tessera_backend::FrameExtents::default()),
            state: tessera_backend_test_support::ordinary(),
            membership: WorkspaceId::new(0).into(),
            output: None,
        }];
        static FACTORY: IsolatedFactory = IsolatedFactory(Some(&SCRIPT));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, "layouts: [tall]\n").unwrap();
        let mut session = scripted_session(path, &FACTORY);
        session.observe_backend().unwrap();
        let output = session.state.tiled_outputs()[0];
        let now = Instant::now();
        let reads = Arc::new(AtomicUsize::new(0));
        session.set_clock(Box::new(CountingClock(Arc::clone(&reads), now)));
        session.effects.push(Effect::MoveWindowToOutput {
            window: WindowId::new(1),
            output,
        });

        session.flush_effects_at(now).unwrap();

        assert_eq!(reads.load(Ordering::SeqCst), 0, "the drain read the clock");
    }
}
