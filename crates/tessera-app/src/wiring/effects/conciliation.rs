// SPDX-License-Identifier: GPL-3.0-or-later
//! The frame plan and the corrections the conciliator asks of the backend.

use super::*;
use tessera_core::WindowIntentKind;
use tessera_core::observed::WindowMove;

impl App {
    /// Logs and records the frame plan one output receives, so the host log
    /// shows what every output was given in a relayout.
    ///
    /// Windows the compositor owns leave the plan first: a window Tessera
    /// placed in real fullscreen that lost the zoom slot returns through the
    /// fullscreen facet before its tile lands, so the decorations come back
    /// with it. A fullscreen Tessera did not place (the user's own F11 or the
    /// macOS green button) is never touched: it holds no tile while the OS
    /// reports it fullscreen and tiles again when it leaves.
    ///
    /// `script` is the custom layout that gave the placements, if one did.
    pub(in crate::wiring) fn plan_output_frames(
        &mut self,
        output: OutputId,
        placements: Vec<tessera_core::layout::Placement>,
        script: Option<&str>,
    ) -> Result<(), EffectFailure> {
        if self.monitors.held() {
            self.frames.owe(RelayoutCause::OutputGeometry);
            return Ok(());
        }
        self.exit_stale_fullscreen(output)?;
        let verbose = self
            .store
            .config
            .preferences()
            .is_ok_and(|preferences| preferences.debug_layout_info);
        frame_conciliation::trace::log_output_plan(&self.localizer, output, &placements, verbose);
        for placement in &placements {
            self.record_move(placement.window);
        }
        self.frames.plan_frames(output, placements, script);
        Ok(())
    }

    /// Returns every window on `output` that Tessera placed in real fullscreen
    /// through the fullscreen facet, unless it still holds the zoom slot. A
    /// fullscreen Tessera did not place (the user's) is never in the set.
    fn exit_stale_fullscreen(&mut self, output: OutputId) -> Result<(), EffectFailure> {
        let stale: Vec<WindowId> = self
            .state
            .windows
            .values()
            .filter(|window| {
                window.output() == output
                    && window.observed.fullscreen.is_known_true()
                    && self.frames.placed_fullscreen.contains(&window.id())
                    && Some(window.id()) != self.state.zoomed_window
            })
            .map(|window| window.id())
            .collect();
        if stale.is_empty() || self.backend.window_fullscreen().is_err() {
            return Ok(());
        }
        for window in stale {
            let exited = self
                .backend
                .window_fullscreen()
                .and_then(|facet| facet.set_fullscreen(window, false));
            self.frames.placed_fullscreen.remove(&window);
            self.window_effect_outcome(exited, BackendOperation::WindowFullscreen)?;
        }
        Ok(())
    }

    /// Hands the reconciler the windows the plan about to be committed covers.
    /// Recorded when the retile executes, not when a layout answers: an output
    /// whose placements wait for a layout (or fit nothing) still plans for this set.
    pub(super) fn record_membership(&mut self) {
        self.frames.record_membership(&self.state);
    }

    /// Tiles again the windows that floated for lack of space and fit on `output` now.
    /// Returns whether one did, which makes frames computed before it stale.
    pub(super) fn readmit_windows(&mut self, output: OutputId) -> bool {
        if self.custom_layout_of(Some(output)).is_some() {
            return false;
        }
        let policy = self.overflow_policy();
        let readmitted = tessera_core::overflow::readmit(&mut self.state, output, policy);
        self.overflow.sync_readmitted(&self.state);
        !readmitted.is_empty()
    }

    /// Traces and queues one retile of `output`.
    pub(in crate::wiring) fn push_retile(&mut self, output: OutputId, cause: RelayoutCause) {
        frame_conciliation::trace::log_relayout(&self.localizer, output, cause);
        self.frames
            .feedback
            .relayout(&self.localizer, output, cause, self.clock.now());
        self.effects.push(Effect::Retile { output });
    }

    /// Queues a retile of every output in scope and executes it.
    pub(in crate::wiring) fn retile_all(&mut self, cause: RelayoutCause) -> Result<(), AppError> {
        self.retile_all_at(cause, self.clock.now())
    }

    /// `retile_all` judging the conciliation against `now` (see `flush_effects_at`).
    pub(in crate::wiring) fn retile_all_at(
        &mut self,
        cause: RelayoutCause,
        now: Instant,
    ) -> Result<(), AppError> {
        self.push_retile_all(cause);
        self.flush_effects_at(now)?;
        if self.problems.first_failure.take().is_some() {
            self.record_preferences_change(tessera_ui::SessionChange::Values);
        }
        Ok(())
    }

    /// Queues a retile of every output in scope.
    pub(in crate::wiring) fn push_retile_all(&mut self, cause: RelayoutCause) {
        if self.monitors.held() {
            self.frames.owe(cause);
            return;
        }
        for output in self.state.tiled_outputs() {
            self.push_retile(output, cause);
        }
    }

    /// Queues the effects a core command returned. A command that changes the
    /// tiling of a workspace passes its `cause`, which is logged for every
    /// re-tile among them at the point it is queued.
    pub(in crate::wiring) fn queue_command_effects(
        &mut self,
        effects: Vec<Effect>,
        cause: Option<RelayoutCause>,
    ) {
        if effects.is_empty() && !self.state.policy.tiling_enabled {
            self.record_membership();
        }
        self.overflow.sync_readmitted(&self.state);
        if let Some(cause) = cause {
            for effect in &effects {
                if let Effect::Retile { output } = effect {
                    frame_conciliation::trace::log_relayout(&self.localizer, *output, cause);
                }
            }
        }
        self.effects.extend(effects);
    }

    pub(in crate::wiring) fn focus_window_effect(
        &self,
        window: WindowId,
    ) -> Result<(), EffectFailure> {
        let facet = self
            .backend
            .window_focus_request()
            .map_err(effect_backend_error)?;
        applied_or_unsupported(facet.focus(window), BackendOperation::WindowFocusRequest)?;
        if self
            .store
            .config
            .preferences()
            .is_ok_and(|p| p.mouse_follows_focus)
        {
            // A warp the filter refuses is a safe no-op: focus already moved. The outcome
            // (or a backend error) is still logged, since a missing warp is otherwise silent.
            match facet.warp_pointer(window) {
                Ok(result) => tracing::debug!(event = "WarpPointer", ?window, ?result),
                Err(error) => tracing::warn!(event = "WarpPointerFailed", ?window, %error),
            }
        }
        Ok(())
    }

    /// Re-tiles under the window limit, minimizing the windows over it
    /// first, as a core command does (`MinimizeWindow` before the frames).
    pub(in crate::wiring) fn retile_under_window_limit(
        &mut self,
        cause: RelayoutCause,
    ) -> Result<(), AppError> {
        let over_limit: Vec<WindowId> = self
            .state
            .tiled_outputs()
            .into_iter()
            .flat_map(|output| tessera_core::windows_to_minimize_for_output(&self.state, output))
            .collect();
        self.effects.extend(
            over_limit
                .into_iter()
                .map(|window| Effect::MinimizeWindow { window }),
        );
        self.retile_all(cause)
    }

    /// One conciliation step: the frame plan reaches the conciliator, which
    /// compares every order with the latest observation, and its corrections
    /// are sent.
    ///
    /// A window the plan places is Tessera's to size from here on: the size
    /// it has now is the last that is its own (`float-small-windows` judges
    /// it), so the geometry Tessera sends cannot float it later.
    pub(in crate::wiring) fn conciliate(&mut self, now: Instant) -> Result<(), EffectFailure> {
        if self.monitors.held() {
            return Ok(());
        }
        let plan = self.frames.frame_plan(&self.state);
        let windows: Vec<_> = self.state.windows.keys().copied().collect();
        for window in windows {
            let planned = plan
                .iter()
                .find(|placement| placement.window == window)
                .map(|placement| placement.frame);
            self.state.cancel_size_measurement(window, planned);
        }
        for placement in &plan {
            self.state.freeze_natural_size(placement.window);
        }
        self.frames.conciliator.plan_frames(&plan);
        for placement in &plan {
            if let Some(intent) = self
                .state
                .window(placement.window)
                .and_then(|window| window.intent.output.as_ref())
            {
                self.frames.conciliator.own_output_frame(
                    placement.window,
                    intent.value,
                    placement.frame,
                    intent.operation.clone(),
                );
            }
        }
        self.reconcile_at(now)
    }

    /// The windows the conciliator leaves alone: the ones a pointer drag holds, and the one
    /// whose drop waits for the system's tiler.
    pub(in crate::wiring) fn held_windows(&self) -> HashSet<WindowId> {
        let mut held = self.backend.held_windows();
        held.extend(self.drop_hold.window());
        held.extend(self.monitors.dropped);
        held
    }

    /// Reconciles the conciliator's current orders with the latest
    /// observation and sends the corrections it decides.
    ///
    /// The windows a pointer drag holds (move or resize) are the backend's
    /// to tell: the conciliator leaves them alone, so a tiled window is not
    /// pulled back under the user's pointer, and their deadlines wait for the
    /// release.
    ///
    /// An iconify or workspace order the conciliator gave up on stops
    /// overriding the observation, so the window is placed where the window
    /// manager really keeps it.
    pub(in crate::wiring) fn reconcile_now(&mut self) -> Result<(), EffectFailure> {
        self.reconcile_at(self.clock.now())
    }

    /// `reconcile_now` against an instant the caller already read.
    pub(in crate::wiring) fn reconcile_at(&mut self, now: Instant) -> Result<(), EffectFailure> {
        if self.monitors.held() {
            return Ok(());
        }
        self.frames.feedback.flush_due(&self.localizer, now);
        let held = self.held_windows();
        for &window in &held {
            self.state.cancel_size_measurement(window, None);
        }
        for index in 0..self.frames.observed().len() {
            let seen = &self.frames.observed()[index];
            let window = seen.window;
            if held.contains(&window) {
                continue;
            }
            if !seen.mapped || seen.fullscreen {
                self.state.defer_size_measurement(window);
                self.frames.conciliator.cancel_limit_measurement(window);
                continue;
            }
            let observed = seen.frame;
            if self.is_provisional(window, observed) {
                self.state.cancel_size_measurement(window, None);
                self.frames.conciliator.cancel_limit_measurement(window);
                continue;
            }
            if self
                .state
                .window(window)
                .is_some_and(|w| self.layouts.job_in_flight(w.output()))
            {
                self.state.defer_size_measurement(window);
                self.frames.conciliator.cancel_limit_measurement(window);
                continue;
            }
            if let Some(planned) = self.frames.conciliator.planned_frame(window) {
                self.corroborate_size_limit(window, planned, observed)?;
            }
            if let Some((first, target)) = self.state.size_measurement_request(window, observed)
                && !self.frames.conciliator.measure_frame(
                    window,
                    first.requested,
                    target,
                    tessera_core::conciliation::MeasurementPurpose::ConfirmLimit(first),
                )
            {
                self.state.defer_size_measurement(window);
            }
        }
        if !self.state.policy.tiling_enabled {
            self.frames.withdraw_window_limit();
        }
        let decision = self.frames.reconcile(&held, now);
        frame_conciliation::trace::log_reconciliation(
            &self.localizer,
            self.frames.reconciliation(),
        );
        for (window, kind, movement) in decision.released {
            if self
                .state
                .release_order_intent(window, kind, movement.as_ref())
            {
                self.retile_window_output(window, RelayoutCause::ConciliationReleased);
            }
        }
        self.monitor_reconciled(now);
        self.react_to_give_ups()?;
        self.execute_corrections(&decision.corrections)
    }

    /// Sends every correction; a vanished window is skipped, and the first
    /// other failure is returned once all of them were tried.
    fn execute_corrections(&mut self, corrections: &[Correction]) -> Result<(), EffectFailure> {
        if corrections.is_empty() {
            return Ok(());
        }
        let skipped = self.localizer.text(LOG_EFFECTS_CORRECTION_SKIPPED);
        let mut failure: Option<AppError> = None;
        for correction in corrections {
            frame_conciliation::trace::log_correction(&self.localizer, correction);
            if let Err(error) = self.execute_correction(correction)
                && let Some(error) = error.fatal(&skipped)
            {
                if let Some(first) = &mut failure {
                    first.keep_refusals_from(&error);
                } else {
                    failure = Some(error);
                }
            }
        }
        failure.map_or(Ok(()), |error| Err(EffectFailure::Fatal(error)))
    }

    /// Executes one correction: the only place the session asks the backend
    /// for a frame, an iconify on the conciliator's behalf, or a move to a
    /// workspace the conciliator ordered.
    fn execute_correction(&mut self, correction: &Correction) -> Result<(), EffectFailure> {
        let movement = correction.movement().cloned();
        match *correction {
            Correction::RequestFrame { window, frame, .. } => {
                // The zoom slot on a Real backend is the OS mode, not a tile:
                // the fullscreen facet places the window, and the layout frame
                // retires against the plan instead of moving a window the
                // compositor owns. A backend without the facet keeps the
                // model-side zoom it always had.
                if self.state.zoomed_window == Some(window)
                    && self.backend.window_fullscreen().is_ok()
                {
                    let owned = self
                        .state
                        .window(window)
                        .is_some_and(|observed| observed.observed.fullscreen.is_known_true());
                    if !owned {
                        let entered = self
                            .backend
                            .window_fullscreen()
                            .and_then(|facet| facet.set_fullscreen(window, true));
                        self.window_effect_outcome(entered, BackendOperation::WindowFullscreen)?;
                        self.frames.placed_fullscreen.insert(window);
                    }
                    self.frames
                        .conciliator
                        .withdraw(window, tessera_core::conciliation::Order::Frame(frame));
                    return Ok(());
                }
                let delivered = self
                    .unmaximize_for_tile(window, frame)
                    .and_then(|()| self.send_frame(window, frame));
                if let Err(error) = delivered {
                    if let Some(movement) =
                        movement.filter(|movement| movement.operation().origin().refusal_is_final())
                    {
                        self.take_back_move(&movement);
                        return Err(EffectFailure::Fatal(
                            error.into_app_error().with_refused_move(movement),
                        ));
                    }
                    return Err(error);
                }
                Ok(())
            }
            Correction::Iconify { window } => {
                let sent = self
                    .backend
                    .window_minimize()
                    .and_then(|facet| facet.minimize_window(window));
                let delivered = self.window_effect_outcome(sent, BackendOperation::WindowMinimize);
                if delivered.is_err()
                    && self
                        .state
                        .window(window)
                        .is_some_and(|snapshot| snapshot.intent.minimized.is_some())
                {
                    // The window manager never received the iconify: the
                    // order is taken back, the window is not minimized, and
                    // it is tiled again.
                    self.take_back(
                        window,
                        Order::Iconify,
                        WindowIntentKind::Minimized,
                        RelayoutCause::IconifyWithdrawn,
                    );
                }
                delivered
            }
            Correction::MoveToWorkspace {
                window, workspace, ..
            } => {
                let moved = self.backend.window_workspace_move().and_then(|facet| {
                    facet.move_window_to(window, BackendWorkspaceId::new(workspace.raw()))
                });
                let delivered =
                    applied_or_unsupported(moved, BackendOperation::WindowWorkspaceMove);
                if let Err(error) = delivered {
                    if let Some(movement) =
                        movement.filter(|movement| movement.operation().origin().refusal_is_final())
                    {
                        self.take_back_move(&movement);
                        return Err(EffectFailure::Fatal(
                            error.into_app_error().with_refused_move(movement),
                        ));
                    }
                    return Err(error);
                }
                Ok(())
            }
        }
    }

    fn take_back_move(&mut self, movement: &WindowMove) {
        self.frames.conciliator.withdraw_move(movement);
        self.state.withdraw_refused_intent(movement);
        self.retile_window_output(movement.window(), RelayoutCause::MoveWithdrawn);
    }

    /// Takes back an order whose request failed: the window stays as it is observed, and its
    /// output is laid out again.
    fn take_back(
        &mut self,
        window: WindowId,
        order: Order,
        intent: WindowIntentKind,
        cause: RelayoutCause,
    ) {
        self.frames.conciliator.withdraw(window, order);
        self.state.drop_intent(window, intent);
        self.retile_window_output(window, cause);
    }

    /// Takes a window out of the maximized state before its tile frame: a
    /// maximized window ignores the frame it is given.
    ///
    /// Only when the frame is the window's tile in the current frame plan,
    /// which holds only windows tiled on the active workspace with tiling on.
    /// A floating window, one on another workspace, every window while tiling
    /// is off, and a frame that is not a tile (a throw to another output, the
    /// initial geometry restored at exit) keep the state the user gave them;
    /// the backend never decides it on its own. A backend that cannot
    /// unmaximize has nothing to undo.
    fn unmaximize_for_tile(&mut self, window: WindowId, frame: Rect) -> Result<(), EffectFailure> {
        let tile = self.frames.is_planned(&self.state, window, frame);
        if !tile {
            return Ok(());
        }
        let facet = match self.backend.window_maximize() {
            Ok(facet) => facet,
            Err(BackendError::UnsupportedOperation { .. }) => return Ok(()),
            Err(error) => return Err(effect_backend_error(error)),
        };
        let unmaximized = facet.unmaximize(window);
        if matches!(unmaximized, Ok(OperationResult::Unsupported { .. })) {
            // A backend that cannot unmaximize has nothing to undo.
            return Ok(());
        }
        self.window_effect_outcome(unmaximized, BackendOperation::WindowUnmaximize)
    }

    /// Sends one frame. An asynchronous backend answers through a later
    /// `GeometryReconciled` event; a synchronous one answers here.
    fn send_frame(&mut self, window: WindowId, frame: Rect) -> Result<(), EffectFailure> {
        self.window_sessions.denied.remove(&window);
        let id = self.diagnostics.record_geometry_dispatched(window, frame);
        match self
            .backend
            .geometry_submit()
            .and_then(|facet| facet.submit(window, frame))
        {
            Ok(()) => return Ok(()),
            Err(BackendError::UnsupportedOperation { .. }) => {}
            Err(error) => {
                self.diagnostics.record_geometry_failed(id);
                return Err(effect_backend_error(error));
            }
        }
        let result = self
            .backend
            .geometry_request()
            .and_then(|facet| facet.request(window, frame));
        let result = match result {
            Ok(result) => result,
            Err(error) => {
                self.diagnostics.record_geometry_failed(id);
                return Err(effect_backend_error(error));
            }
        };
        match result {
            tessera_backend::OperationResult::Applied { observed, .. }
            | tessera_backend::OperationResult::Partial {
                observed: Some(observed),
                ..
            } => {
                // The synchronous answer is the confirmation: the feedback closes the operation in the trail.
                self.diagnostics.record_geometry_reread(window, &observed);
                self.record_geometry_feedback(observed);
                self.react_to_geometry(observed)
            }
            tessera_backend::OperationResult::Denied { reason } => {
                self.diagnostics.record_geometry_failed(id);
                self.window_sessions.denied.insert(window, reason);
                Err(self.window_refused(BackendOperation::WindowMove, reason))
            }
            // Delivered, not yet observed: the backend's confirmation deadline owns this order's wait.
            tessera_backend::OperationResult::PendingConfirmation { deadline, .. } => {
                self.frames
                    .conciliator
                    .hold_frame_until(window, frame, deadline);
                log_pending_confirmation(&self.localizer, window, frame);
                Ok(())
            }
            tessera_backend::OperationResult::Unsupported { .. }
            | tessera_backend::OperationResult::Partial { observed: None, .. } => {
                self.diagnostics.record_geometry_failed(id);
                Err(EffectFailure::Fatal(AppError::with_detail(
                    AppError::operation_diagnostic_message_id(
                        tessera_backend::DiagnosticCode::OperationAbsent,
                    ),
                    self.localizer
                        .text(crate::message_ids::BACKEND_UNUSABLE_OBSERVATION),
                )))
            }
        }
    }

    /// Queues a retile of the output that holds `window`.
    fn retile_window_output(&mut self, window: WindowId, cause: RelayoutCause) {
        if let Some(output) = self.state.window(window).map(Window::output) {
            self.push_retile(output, cause);
        }
    }
}
