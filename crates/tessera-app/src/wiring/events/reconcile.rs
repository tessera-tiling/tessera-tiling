// SPDX-License-Identifier: GPL-3.0-or-later
//! Draining the backend's event queue: one tick's events and what each asks of the session.

use super::*;

impl App {
    /// Drains the backend's non-blocking event queue and reconciles changed state.
    ///
    /// Focus-follows-mouse is application policy: the backend only reports the
    /// debounced hover, and the toggle lives in the core runtime state.
    ///
    /// The tick ends with one flush, so the conciliator reconciles every
    /// order with the inventory just read even when nothing happened.
    pub(in crate::wiring) fn reconcile_backend_events(&mut self) -> Result<bool, AppError> {
        // The policy is applied at most once per window per drain.
        self.overflow.start_drain();
        // A throw schedules the user's return to the source space. The delay
        // belongs to the session, which owns the clock.
        let mut failure = self.run_pending_workspace_return();
        // Custom layouts answered by the sidecar since the previous tick.
        let layouts_applied = self
            .poll_custom_layouts()
            .map_err(EffectFailure::into_app_error)?;
        // A conciliator deadline that is due judges its orders against the system as it is
        // now, never against a remembered inventory.
        // One reading of the clock per drain: the tick choice and the flush judge the same
        // instant, so a deadline cannot fall between them.
        let now = self.monitor_now();
        let deadline_due = self.monitors.deadline().is_some_and(|d| d <= now)
            || !self.monitors.held()
                && self
                    .frames
                    .conciliator
                    .next_deadline()
                    .is_some_and(|deadline| deadline <= now);
        let mut tick = if deadline_due {
            self.backend.tick_fresh()
        } else {
            self.backend.tick()
        }
        .map_err(|error| {
            if matches!(error, tessera_backend::BackendError::NoInventory) {
                self.missing_monitors();
            }
            AppError::backend_operation(error)
        })?;
        self.diagnostics
            .replace_observation_failures(tick.failures, &self.localizer);
        // A preferences session that had no window manager saw the extension again: the
        // normal selection decides (integrity, handshake, operations); until it accepts, the
        // session keeps claiming nothing and tiling stays off.
        if self.backend.take_reconnected() {
            self.reopen_backend();
        }
        // A grant or a revocation re-opens the backend when its events are applied below, so
        // the inventory this tick read belongs to the session being replaced: its window
        // metadata is gone with it. The new session reads its own on its first tick.
        if tick.events.iter().any(|event| {
            matches!(
                event,
                BackendEvent::SessionInvalidated {
                    reason: SessionInvalidation::PermissionGranted
                        | SessionInvalidation::PermissionRevoked,
                    ..
                }
            )
        }) {
            tick.snapshot = None;
        }
        if let Some(snapshot) = &tick.snapshot {
            self.capture(snapshot);
        } else if tick.no_inventory || self.state.validity.resync_required() {
            self.missing_monitors();
        } else if tick.events.contains(&BackendEvent::OutputsChanged) {
            // The inventory of this change is still to come: no monitor is known to be away.
            self.monitors.pause_recording();
        }
        let events = tick.events;
        if let Ok(facet) = self.backend.hotkey_register() {
            match facet.poll_reregister_keymap() {
                Ok(Some(tessera_backend::OperationResult::Applied { observed, .. })) => {
                    report_shortcut_collisions(&self.localizer, observed.collisions());
                    self.shortcuts.pending = false;
                    self.shortcuts.release_due = true;
                    self.shortcuts.registration = Some(observed.collisions().to_vec());
                    self.record_preferences_change(tessera_ui::SessionChange::Values);
                }
                Ok(Some(non_applied)) => {
                    self.shortcuts.release_due |= super::shortcuts::may_hold_keys(&non_applied);
                    let error =
                        super::shortcuts::shortcut_operation_error("register", &non_applied);
                    self.reregister_failed(&error);
                }
                Err(error) => {
                    self.reregister_failed(&error);
                }
                Ok(None) => {}
            }
        }
        if events.is_empty() {
            let resync_required = self.state.validity.resync_required();
            let observed = !resync_required && tick.snapshot.is_some();
            let observation = match tick.snapshot {
                Some(snapshot) if !resync_required => self.observe_backend_snapshot(snapshot),
                _ => Ok(()),
            };
            let (refreshed, settle_failure) = self.settle_drops(Vec::new());
            observation?;
            let tail = self.tile_after_tick(None, observed || refreshed, now);
            return match failure.or(settle_failure).or_else(|| tail.err()) {
                Some(error) => Err(error),
                None => Ok(layouts_applied),
            };
        }
        self.track_pick(&events);

        // The session's own validity is settled before any event is applied:
        // an invalidated session must not dispatch a mutation from a stale
        // snapshot, and the invalidation reaches the core before the relayout
        // filter below.
        self.apply_session_validity(&events);
        let resync_required = self.state.validity.resync_required();

        // Keyboard re-registration failure logs a warning and notifies the HUD,
        // but does not abort or fail the tick: geometry conciliation continues.
        if events
            .iter()
            .any(|event| matches!(event, BackendEvent::KeyboardLayoutChanged))
            && let Err(error) = self.reregister_keyboard()
        {
            self.reregister_failed(&error);
        }
        if !resync_required && let Some(error) = self.drain_focus_follows_mouse(&events) {
            failure.get_or_insert(error);
        }

        let scripts = self.custom_layouts_in_use();
        self.layouts.queue_changes(&scripts, &events);

        let latest_resizes: HashMap<WindowId, Rect> = events
            .iter()
            .filter_map(|e| match e {
                BackendEvent::WindowResizedByMouse { window, frame } => Some((*window, *frame)),
                BackendEvent::WindowAppeared(_)
                | BackendEvent::WindowDisappeared(_)
                | BackendEvent::WindowFrameChanged { .. }
                | BackendEvent::WindowStateChanged { .. }
                | BackendEvent::WindowMetadataChanged(_)
                | BackendEvent::PointerEntered(_)
                | BackendEvent::WindowDragged { .. }
                | BackendEvent::WindowDropped { .. }
                | BackendEvent::GeometryReconciled(_)
                | BackendEvent::WindowClicked(_)
                | BackendEvent::ActiveWindowChanged(_)
                | BackendEvent::WorkspaceChanged(_)
                | BackendEvent::OutputsChanged
                | BackendEvent::KeyboardLayoutChanged
                | BackendEvent::ShortcutTriggered(_)
                | BackendEvent::WindowPicked { .. }
                | BackendEvent::PickCancelled
                | BackendEvent::CapabilitiesChanged
                | BackendEvent::SessionInvalidated { .. }
                | BackendEvent::SnapshotReady { .. } => None,
            })
            .collect();

        // Drops the tick's own drops pushed out of the hold, settled once it is observed.
        let mut older_drops = Vec::new();
        for event in &events {
            // The pointer has the window again: its next release is a drop of its own.
            if let BackendEvent::WindowDragged { window, .. }
            | BackendEvent::WindowResizedByMouse { window, .. } = event
            {
                self.drop_hold.cancel(*window);
            }
            // The gesture ended with no drop: where it began says nothing about the next one.
            if let BackendEvent::WindowResizedByMouse { .. } = event {
                self.drag_origin = None;
            }
            match event {
                BackendEvent::WindowClicked(window) if !resync_required => {
                    self.state.observe_window_click(*window);
                }
                // A backend with no workspace of its own (macOS Spaces) reports a switch as a
                // change of the one workspace it has: `select_workspace` never runs, so the
                // HUD the Space-change preference asks for is owed to the next observation.
                BackendEvent::WorkspaceChanged(workspace)
                    if workspace.raw() == self.state.workspace.raw() =>
                {
                    self.space_change_announcement_owed = true;
                }
                BackendEvent::ShortcutTriggered(action) => {
                    // Without the Accessibility grant no window can be touched: say why the
                    // key did nothing instead of failing the tick on a refused write.
                    if action.as_str() != tessera_core::actions::ids::SHOW_SHORTCUTS {
                        self.close_panel();
                    }
                    if self.accessibility_withheld()
                        && action.as_str() != tessera_core::actions::ids::SHOW_SHORTCUTS
                    {
                        let notice = self.localizer.text(
                            self.ui
                                .permission_pane
                                .shortcut_needs_grant_log_id()
                                .as_str(),
                        );
                        tracing::warn!(shortcut = %action.as_str(), "{notice}");
                        if let Some(shown) = self.shortcut_needs_accessibility_notice() {
                            self.push_feedback(shown);
                        }
                        continue;
                    }
                    if let tessera_backend::ShortcutAction::OpenSession(slot) = action {
                        self.press_session(*slot);
                        continue;
                    }
                    match self
                        .end_monitor_wait()
                        .map_err(EffectFailure::Fatal)
                        .and_then(|()| self.execute_event_action(&action.as_str()))
                    {
                        Ok(()) => {}
                        // Without Pro, or with a broken file, say why the key did nothing.
                        Err(EffectFailure::Transient(error))
                            if [
                                tessera_i18n::ids::ERROR_PRO_REQUIRED,
                                tessera_i18n::ids::ERROR_CONFIG_PAUSED,
                            ]
                            .contains(&error.message_id()) =>
                        {
                            self.push_feedback(error.notice(&self.localizer));
                        }
                        Err(error) => {
                            if let Some(error) = error.fatal(
                                &self.localizer.text(LOG_EVENTS_IGNORED_STALE_SHORTCUT_EVENT),
                            ) {
                                // An action with no command is a usage error, not a
                                // failure of the backend.
                                if error.message_id() == message_ids::USAGE {
                                    tracing::warn!(
                                        %error,
                                        "{}",
                                        self.localizer.text(LOG_EVENTS_SHORTCUT_NAMES_NO_COMMAND)
                                    );
                                } else if [
                                    message_ids::BACKEND_UNSUPPORTED,
                                    message_ids::OUTPUT_WITHOUT_WINDOW,
                                ]
                                .contains(&error.message_id())
                                {
                                    // What this desktop cannot do for a key is an answer to the user.
                                    // Counted as a failure, a held key would stop the session.
                                    let notice = error.notice(&self.localizer);
                                    tracing::warn!(shortcut = %action.as_str(), "{}", notice.text);
                                    self.push_feedback(notice);
                                } else if error.message_id() == message_ids::WINDOWS_NOT_BACK {
                                    // The put-back showed its own card.
                                    tracing::warn!(
                                        shortcut = %action.as_str(),
                                        "{}",
                                        error.render(&self.localizer)
                                    );
                                } else {
                                    failure.get_or_insert(error);
                                }
                            }
                        }
                    }
                }
                BackendEvent::WindowDropped {
                    window,
                    target: drop_target,
                } => older_drops.extend(self.hold_or_handle_drop(*window, *drop_target)),
                BackendEvent::WindowDragged { window, frame } => {
                    tracing::debug!(event = "WindowDragged", ?window, ?frame);
                    self.note_drag_origin(*window);
                }
                BackendEvent::WindowResizedByMouse { window, frame }
                    if latest_resizes.get(window) == Some(frame) =>
                {
                    let mouse_resizes = self.store.config.mouse_resizes_windows();
                    tracing::debug!(
                        ?window,
                        ?frame,
                        mouse_resizes,
                        "{}",
                        self.localizer.text(LOG_EVENTS_POINTER_RESIZE_RECEIVED)
                    );
                    if mouse_resizes {
                        self.apply_resized_ratio(*window, *frame);
                    }
                }
                BackendEvent::WindowResizedByMouse { window, frame } => {
                    tracing::debug!(
                        ?window,
                        ?frame,
                        latest = ?latest_resizes.get(window),
                        "{}",
                        self.localizer.text(LOG_EVENTS_POINTER_RESIZE_IGNORED)
                    );
                }
                BackendEvent::GeometryReconciled(outcome) => {
                    if resync_required {
                        // The outcome belongs to an invalidated snapshot.
                        continue;
                    }
                    self.diagnostics.record_geometry_event(outcome);
                    if let Err(error) = self.reconcile_geometry(*outcome)
                        && let Some(error) = error.fatal(
                            &self
                                .localizer
                                .text(LOG_EVENTS_IGNORED_STALE_GEOMETRY_OUTCOME),
                        )
                    {
                        failure.get_or_insert(error);
                    }
                }
                BackendEvent::SessionInvalidated { .. } | BackendEvent::SnapshotReady { .. } => {
                    // Settled before the dispatch loop.
                }
                BackendEvent::WindowDisappeared(window) => {
                    self.diagnostics
                        .retain_geometry_pending(|pending| pending != *window);
                }
                // Handled by the relayout pass or the focus/hover/pick paths, not per-event dispatch.
                BackendEvent::WindowAppeared(_)
                | BackendEvent::WindowFrameChanged { .. }
                | BackendEvent::WindowStateChanged { .. }
                | BackendEvent::WindowMetadataChanged(_)
                | BackendEvent::PointerEntered(_)
                | BackendEvent::WindowClicked(_)
                | BackendEvent::ActiveWindowChanged(_)
                | BackendEvent::WorkspaceChanged(_)
                | BackendEvent::OutputsChanged
                | BackendEvent::KeyboardLayoutChanged
                | BackendEvent::WindowPicked { .. }
                | BackendEvent::PickCancelled
                | BackendEvent::CapabilitiesChanged => {}
            }
        }

        let relayout = FrameConciliation::cause_of_events(&events, self.drop_hold.window());
        // A tick without an inventory still applies its events; only its
        // observation waits for the next tick.
        let mut observed = !resync_required && tick.snapshot.is_some();
        let observation = match tick.snapshot {
            Some(snapshot) if !resync_required => self.observe_backend_snapshot(snapshot),
            _ => Ok(()),
        };
        let (refreshed, settle_failure) = self.settle_drops(older_drops);
        observed |= refreshed;
        let tail = observation
            .and_then(|()| settle_failure.map_or(Ok(()), Err))
            .and_then(|()| self.tile_after_tick(relayout, observed, now));
        match failure.or_else(|| tail.err()) {
            Some(error) => Err(error),
            None => Ok(true),
        }
    }

    /// Forgets the live registration, logs the failure and tells the HUD.
    fn reregister_failed(&mut self, error: &dyn std::fmt::Display) {
        self.shortcuts.pending = false;
        self.shortcuts.registration = None;
        let msg = self.localizer.text(LOG_EVENTS_SHORTCUT_REREGISTER_FAILED);
        tracing::warn!(%error, "{}", msg);
        self.push_feedback(
            tessera_ui::hud::HudNotice::from(msg)
                .with_level(tessera_ui::toolkit::component::Level::Failure),
        );
    }

    /// Registers the shortcuts again after a keyboard layout change.
    ///
    /// `reregister_keymap` reuses the cached shortcut inventory to avoid blocking
    /// the tick on slow external IPC queries, and updates registered shortcuts for the new keymap.
    fn reregister_keyboard(&mut self) -> Result<(), AppError> {
        let bindings = self.wanted_keys()?;
        let facet = self
            .backend
            .hotkey_register()
            .map_err(AppError::backend_operation)?;
        let res = facet
            .reregister_keymap(&bindings)
            .map_err(AppError::backend_operation)?;
        self.shortcuts.release_due |= super::shortcuts::may_hold_keys(&res);
        match res {
            tessera_backend::OperationResult::Applied { observed, .. } => {
                report_shortcut_collisions(&self.localizer, observed.collisions());
                self.shortcuts.pending = false;
                self.shortcuts.registration = Some(observed.collisions().to_vec());
                self.record_preferences_change(tessera_ui::SessionChange::Values);
                Ok(())
            }
            tessera_backend::OperationResult::PendingConfirmation { .. } => Ok(()),
            non_applied => Err(super::shortcuts::shortcut_operation_error(
                "register",
                &non_applied,
            )),
        }
    }

    /// Focuses the window the pointer entered last, when focus follows the
    /// mouse; answers a fatal failure for the tick to return once its batch
    /// is applied.
    fn drain_focus_follows_mouse(&mut self, events: &[BackendEvent]) -> Option<AppError> {
        if !self.state.policy.focus_follows_mouse {
            return None;
        }
        let hovered = events.iter().rev().find_map(|event| match event {
            BackendEvent::PointerEntered(window) => Some(*window),
            BackendEvent::WindowAppeared(_)
            | BackendEvent::WindowDisappeared(_)
            | BackendEvent::WindowFrameChanged { .. }
            | BackendEvent::WindowStateChanged { .. }
            | BackendEvent::WindowMetadataChanged(_)
            | BackendEvent::WindowDragged { .. }
            | BackendEvent::WindowDropped { .. }
            | BackendEvent::WindowResizedByMouse { .. }
            | BackendEvent::GeometryReconciled(_)
            | BackendEvent::WindowClicked(_)
            | BackendEvent::ActiveWindowChanged(_)
            | BackendEvent::WorkspaceChanged(_)
            | BackendEvent::OutputsChanged
            | BackendEvent::KeyboardLayoutChanged
            | BackendEvent::ShortcutTriggered(_)
            | BackendEvent::WindowPicked { .. }
            | BackendEvent::PickCancelled
            | BackendEvent::CapabilitiesChanged
            | BackendEvent::SessionInvalidated { .. }
            | BackendEvent::SnapshotReady { .. } => None,
        });
        if let Some(window) = hovered.filter(|window| self.state.active_window() != Some(*window))
            && let Err(error) = self.focus_window_effect(window)
        {
            return error.fatal(
                &self
                    .localizer
                    .text(LOG_EVENTS_IGNORED_FOCUS_FOR_VANISHED_WINDOW),
            );
        }
        None
    }

    /// Settles the session's validity from the events of one drain.
    ///
    /// `SessionInvalidated` puts the session in `ResyncRequired`: the previous
    /// snapshot stops being current state, so nothing is dispatched from it.
    /// `SnapshotReady` releases the session again, and only after a complete,
    /// validated snapshot of the current epoch.
    fn apply_session_validity(&mut self, events: &[BackendEvent]) {
        for event in events {
            match event {
                BackendEvent::SessionInvalidated { reason, .. } => {
                    let change = self
                        .translator
                        .translate_invalidation(&format!("{reason:?}"));
                    self.state.observe(change);
                    tracing::warn!("{}", self.localizer.text(LOG_EVENTS_SESSION_INVALIDATED));
                    match reason {
                        SessionInvalidation::PermissionRevoked => {
                            tracing::warn!(
                                "{}",
                                self.localizer.text(LOG_EVENTS_PERMISSION_REVOKED)
                            );
                            // One notice per transition: the user sees tiling stop.
                            self.feedback.push(HudNotice::new(
                                HudMessage::PermissionRevoked,
                                &self.localizer,
                            ));
                            self.reopen_backend();
                        }
                        SessionInvalidation::PermissionGranted => {
                            tracing::info!(
                                "{}",
                                self.localizer.text(LOG_EVENTS_PERMISSION_GRANTED)
                            );
                            if !self.first_question {
                                self.feedback.push(HudNotice::new(
                                    HudMessage::PermissionGranted,
                                    &self.localizer,
                                ));
                            }
                            self.reopen_backend();
                        }
                        // The integration's grabs went with its session.
                        SessionInvalidation::SessionRestarted
                        | SessionInvalidation::IntegrationLost => {
                            self.shortcuts.pending = false;
                            self.shortcuts.registration = None;
                            self.shortcuts.release_due = false;
                            self.shortcuts.disconnected = true;
                        }
                        SessionInvalidation::EventLoss => {}
                    }
                }
                BackendEvent::SnapshotReady { .. } => {
                    self.state.validity.validate();
                    // A configuration projected while the integration was gone left tiling off.
                    self.tile_as_the_backend_allows();
                    if std::mem::take(&mut self.shortcuts.disconnected) && self.shortcuts.wanted {
                        match self.register_shortcuts() {
                            Ok(collisions) => {
                                crate::runtime::hud_controller::report_shortcut_collisions(
                                    &self.localizer,
                                    &collisions,
                                )
                            }
                            Err(error) => {
                                crate::runtime::hud_controller::report(&self.localizer, &error);
                            }
                        }
                    }
                }
                BackendEvent::WindowAppeared(_)
                | BackendEvent::WindowDisappeared(_)
                | BackendEvent::WindowFrameChanged { .. }
                | BackendEvent::WindowStateChanged { .. }
                | BackendEvent::WindowMetadataChanged(_)
                | BackendEvent::PointerEntered(_)
                | BackendEvent::WindowDragged { .. }
                | BackendEvent::WindowDropped { .. }
                | BackendEvent::WindowResizedByMouse { .. }
                | BackendEvent::GeometryReconciled(_)
                | BackendEvent::WindowClicked(_)
                | BackendEvent::ActiveWindowChanged(_)
                | BackendEvent::WorkspaceChanged(_)
                | BackendEvent::OutputsChanged
                | BackendEvent::KeyboardLayoutChanged
                | BackendEvent::ShortcutTriggered(_)
                | BackendEvent::WindowPicked { .. }
                | BackendEvent::PickCancelled
                | BackendEvent::CapabilitiesChanged => {}
            }
        }
    }

    /// Tiles, or only flushes, at the end of a tick.
    ///
    /// A tick without an inventory (`observed` false) cannot see what its
    /// relayout events announced: a new window, a moved output. It does not
    /// re-tile, which would only repeat the last layout. Its events are
    /// drained and gone, so the relayout is owed to the next observed tick,
    /// which may carry no event at all. That tick pays it, once. Nor does it
    /// reconcile: its effects run, and the conciliation waits for an
    /// observation.
    fn tile_after_tick(
        &mut self,
        relayout: Option<RelayoutCause>,
        observed: bool,
        now: Instant,
    ) -> Result<(), AppError> {
        if let Some(cause) = relayout {
            self.frames.owe(cause);
        }
        if self.state.validity.resync_required() {
            // The frames were planned from an invalidated snapshot, so they are dropped
            // instead of being sent, with a notice for the user's commands among them.
            // The session keeps observing, and the next validated snapshot re-plans them
            // from what it observes.
            return self
                .flush_effects_classified_or_drop_frames()
                .map_err(EffectFailure::into_app_error);
        }
        if self.monitors.held() {
            if observed && self.monitors.deadline().is_some_and(|d| d <= now) {
                return self.end_monitor_wait();
            }
            return Ok(());
        }
        if !observed {
            // Without an inventory there is nothing new to reconcile: the
            // orders wait for the next observed tick.
            return self.run_effects().map_err(EffectFailure::into_app_error);
        }
        // A backend that reads the button can hold a window that is gone; a resize clears the
        // origin, so its neighbours follow the pointer. A drop that waits is still a move.
        let moving = self.drag_origin.as_ref().is_some_and(|origin| {
            self.state.window(origin.window).is_some()
                && self.held_windows().contains(&origin.window)
        });
        let arranged = if let Some(cause) = self.frames.take_owed_after_drop(moving, now) {
            // A failed flush leaves the relayout unpaid.
            let paid = self.retile_all_at(cause, now);
            if paid.is_err() {
                self.frames.owe(cause);
            }
            paid
        } else {
            // The overflow handling may have queued its re-tiles: they run
            // now, so the window that did not fit is settled in this same
            // drain.
            self.flush_effects_at(now)
        };
        if arranged.is_ok() {
            self.tell_recovery();
        }
        arranged
    }
}

mod resize;
#[cfg(test)]
mod tests;
