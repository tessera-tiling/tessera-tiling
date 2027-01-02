// SPDX-License-Identifier: GPL-3.0-or-later
//! The open windows that a restore can claim, and the steps of each to its saved place.
use super::*;
use tessera_backend::DiagnosticCode;
use tessera_core::WindowIntentKind;
use tessera_core::conciliation::OrderWait;

/// How far one entry of a restore is.
pub(super) struct PlacingEntry {
    window: WindowId,
    /// The outcome its first plan promised.
    promised: RestoreOutcome,
    /// The step last sent, which is not sent again while the observation catches up.
    sent: Option<PlacementStep>,
    /// Whether the pin already had its second request.
    pinned_again: bool,
    /// The output seen before `MoveToOutput` was sent.
    moved_from: Option<OutputId>,
    /// Whether the window has been seen on its saved monitor and workspace.
    in_area: bool,
    /// Whether the conciliator held an order for the window since the step
    /// was sent: a stall without one resends the step instead of waiting out
    /// a hold for nothing.
    seen_open: bool,
    /// Whether the stalled area step was already sent again.
    resent: bool,
}

impl PlacingEntry {
    pub(super) fn forget_area(&mut self) {
        self.in_area = false;
        self.sent = None;
        self.moved_from = None;
        self.seen_open = false;
        self.resent = false;
    }
}

/// What one tick sees of the window's area against the entry's saved area.
pub(super) struct EntryArea {
    pub(super) output: OutputId,
    pub(super) output_pending: bool,
    pub(super) pending: bool,
    pub(super) needs_output: bool,
    pub(super) needs_area: bool,
}
impl App {
    pub(super) fn session_app_id(&self, window: &tessera_core::observed::Window) -> Option<String> {
        if self.platform != Some(tessera_ui::Platform::Windows) {
            return None;
        }
        let pid = self
            .backend
            .window_metadata(window.id())
            .ok()
            .flatten()
            .and_then(|m| m.pid);
        self.window_sessions
            .launcher
            .application_id(pid, &window.observed.identity.executable)
    }

    /// The applications with an open window that Tessera does not manage, as a panel, a dock or
    /// the desktop. A backend that cannot inspect names none.
    pub(super) fn unmanaged_apps(&self) -> Result<HashSet<String>, AppError> {
        let Ok(inspection) = self.backend.inspection() else {
            return Ok(HashSet::new());
        };
        let request = InspectionRequest {
            scope: InspectionScope::All,
            titles: TitleVisibility::Redacted,
        };
        let windows = inspection
            .windows(request, &WindowRuleSet::default())
            .map_err(AppError::backend_operation)?;
        Ok(windows
            .into_iter()
            .filter(|window| !window.is_managed)
            .map(|window| window.app_name)
            .collect())
    }

    /// The windows a restore may claim, with the titles only when an entry asks for one.
    pub(super) fn open_windows(&self, restore: &mut ActiveRestore) -> Vec<OpenWindow> {
        restore
            .app_ids
            .retain(|id, _| self.state.windows.contains_key(id));
        let titles = restore
            .run
            .entries()
            .iter()
            .any(|entry| entry.title_pattern.is_some());
        self.state
            .windows
            .values()
            .filter(|window| capturable(window))
            .map(|window| OpenWindow {
                id: window.id(),
                // The session keeps no stacking order: ties go to the lowest window id.
                stacking: 0,
                identity: {
                    let mut identity = window.application_identity();
                    if self.platform == Some(tessera_ui::Platform::Windows)
                        && let Some(id) = restore
                            .app_ids
                            .entry(window.id())
                            .or_insert_with(|| self.session_app_id(window))
                    {
                        identity.app_user_model_id = Some(id.clone());
                    }
                    identity
                },
                title: titles
                    .then(|| self.backend.window_metadata(window.id()).ok().flatten())
                    .flatten()
                    .map(|metadata| WindowTitle::new(metadata.title)),
            })
            .collect()
    }

    /// The tiled window `window` swaps with to take position `order` of its area, the
    /// last one when the area has fewer; `None` when `window` already holds it.
    pub(super) fn slot_holder(&self, window: WindowId, order: u16) -> Option<WindowId> {
        let observed = self.state.windows.get(&window)?;
        let workspace = observed
            .observed
            .membership
            .workspace_or(self.state.workspace);
        let tiled: Vec<WindowId> =
            self.state
                .area_members(workspace, observed.output())
                .into_iter()
                .filter(|id| {
                    self.state.windows.get(id).is_some_and(|window| {
                        !window.is_floating() && window.placement().is_tiled()
                    })
                })
                .collect();
        let holder = *tiled.get(usize::from(order)).or(tiled.last())?;
        (holder != window).then_some(holder)
    }

    /// Sends one placement step. A transient error is this window's alone; a fatal one is the
    /// session's, and what the conciliator orders for the window stays ordered.
    pub(super) fn place(
        &mut self,
        window: WindowId,
        step: &PlacementStep,
    ) -> Result<(), EffectFailure> {
        self.monitors.exclude(window);
        let unsupported = || {
            EffectFailure::Transient(AppError::new(
                tessera_i18n::ids::ERROR_APP_COMMAND_UNSUPPORTED,
            ))
        };
        let command = match *step {
            PlacementStep::MoveToOutput(output) => Command::MoveWindowToOutput { window, output },
            PlacementStep::MoveToWorkspace(workspace) => {
                Command::MoveWindowToWorkspace { window, workspace }
            }
            PlacementStep::SetFloating(floating) => Command::SetWindowFloating { window, floating },
            PlacementStep::SlotOrder(order) => match self.slot_holder(window, order) {
                Some(right) => Command::SwapWindows {
                    left: window,
                    right,
                },
                None => return Ok(()),
            },
            PlacementStep::SetState(wanted) => {
                let observed = self.state.windows.get(&window).ok_or_else(unsupported)?;
                // No command maximizes or fullscreens a window.
                if wanted.platform_state_differs(observed)
                    || !self
                        .backend
                        .capabilities()
                        .is_available(BackendOperation::WindowSticky)
                {
                    return Err(unsupported());
                }
                Command::SetWindowSticky {
                    window,
                    sticky: wanted.sticky,
                }
            }
            PlacementStep::Frame(target) => {
                if !self
                    .backend
                    .capabilities()
                    .is_available(BackendOperation::WindowMove)
                {
                    return Err(unsupported());
                }
                self.record_move(window);
                self.frames.conciliator.order_frame(window, target);
                return match self.reconcile_now() {
                    Err(EffectFailure::Transient(error)) => {
                        // Another window vanished; the order of this one stands.
                        tracing::debug!(%error, event = "RestoreFrameSkipped");
                        Ok(())
                    }
                    sent => sent,
                };
            }
        };
        self.apply(command).map_err(EffectFailure::Transient)?;
        self.flush_effects_classified()
    }

    /// Sends entry `index` its `next` step, confirms it in place, or gives it up. The error is a
    /// failure of the session, not of the entry.
    pub(super) fn advance_entry(
        &mut self,
        restore: &mut ActiveRestore,
        index: usize,
        window: WindowId,
        next: Option<PlacementStep>,
        promised: RestoreOutcome,
        area: EntryArea,
    ) -> Result<(), AppError> {
        let now = self.clock.now();
        let placing = restore.placing.entry(index).or_insert(PlacingEntry {
            window,
            promised,
            sent: None,
            pinned_again: false,
            moved_from: None,
            in_area: false,
            seen_open: false,
            resent: false,
        });
        let moved_from_output = area.needs_output
            && !area.output_pending
            && placing
                .moved_from
                .is_some_and(|origin| origin != area.output);
        if moved_from_output || (placing.in_area && area.needs_area) {
            restore.quiet_since = now;
            restore.run.confirm(index, RestoreOutcome::MovedByUser);
            return Ok(());
        }
        // A frame still in flight does not move the area: latch presence on
        // the saved monitor and workspace while no output move of ours is out.
        if !area.needs_area && !area.output_pending {
            placing.in_area = true;
        }
        // The state counts a window where it was sent; the entry waits until it is seen there.
        match next {
            None if !area.pending => {
                restore.quiet_since = now;
                restore.run.confirm(index, placing.promised.clone());
            }
            Some(step) if placing.sent != Some(step) => {
                restore.quiet_since = now;
                placing.sent = Some(step);
                placing.seen_open = false;
                placing.resent = false;
                self.window_sessions.denied.remove(&window);
                restore.run.ask(index);
                match self.place(window, &step) {
                    Ok(()) => {
                        if matches!(step, PlacementStep::MoveToOutput(_)) {
                            placing.moved_from = Some(area.output);
                        }
                    }
                    Err(EffectFailure::Transient(error)) => {
                        let error = error.message_id().as_str().to_owned();
                        restore.run.confirm(index, RestoreOutcome::Failed { error });
                    }
                    Err(EffectFailure::Fatal(error)) => {
                        // The conciliator orders no pin, so its second request is made here.
                        if matches!(step, PlacementStep::SetState(_)) {
                            self.state.drop_intent(window, WindowIntentKind::Membership);
                            if placing.pinned_again {
                                let error = error.message_id().as_str().to_owned();
                                restore.run.confirm(index, RestoreOutcome::Failed { error });
                            }
                            placing.pinned_again = true;
                            placing.sent = None;
                        }
                        // A failed move that nothing refused never landed:
                        // forget the send so the next tick plans and sends it
                        // again instead of waiting on an order that is not
                        // running. A refused move stays sent and waits out
                        // its budget.
                        if matches!(
                            step,
                            PlacementStep::MoveToOutput(_) | PlacementStep::MoveToWorkspace(_)
                        ) && error.refused_moves().is_empty()
                        {
                            placing.sent = None;
                        }
                        return Err(error);
                    }
                }
            }
            None
            | Some(
                PlacementStep::MoveToOutput(_)
                | PlacementStep::MoveToWorkspace(_)
                | PlacementStep::Frame(_),
            ) => {
                if self.has_open_order(window, &next) {
                    // Still trying: send nothing more while the order runs. The
                    // stall below still ends the wait, and only a step whose
                    // send left no order behind is resent once.
                    placing.seen_open = true;
                } else if let Some(step) = next
                    && matches!(
                        step,
                        PlacementStep::MoveToOutput(_) | PlacementStep::MoveToWorkspace(_)
                    )
                    && !placing.seen_open
                    && !placing.resent
                {
                    // The first send left no order behind, so nothing will
                    // retry it: send the area step once more.
                    placing.resent = true;
                    restore.quiet_since = now;
                    placing.sent = Some(step);
                    self.window_sessions.denied.remove(&window);
                    restore.run.ask(index);
                    match self.place(window, &step) {
                        Ok(()) => {
                            if matches!(step, PlacementStep::MoveToOutput(_)) {
                                placing.moved_from = Some(area.output);
                            }
                        }
                        Err(EffectFailure::Transient(error)) => {
                            let error = error.message_id().as_str().to_owned();
                            restore.run.confirm(index, RestoreOutcome::Failed { error });
                        }
                        Err(EffectFailure::Fatal(error)) => return Err(error),
                    }
                    return Ok(());
                }
                let denied = self.window_sessions.denied.get(&window).copied();
                let reason = denied.unwrap_or(DiagnosticCode::ConfirmationTimeout);
                restore.run.give_up(
                    index,
                    now.saturating_duration_since(restore.started),
                    AppError::operation_diagnostic_message_id(reason).as_str(),
                );
            }
            Some(_) => {}
        }
        Ok(())
    }

    /// Whether the wait for the `next` step of `window` still holds. An
    /// order only holds the wait when it serves that step, and an order
    /// the backend never saw holds it only for a refused window: the
    /// refusal waits out its budget so the give-up reports it. A failed
    /// send that nothing refused leaves no wait behind, so the next tick
    /// sends the step again at once.
    fn has_open_order(&self, window: WindowId, next: &Option<PlacementStep>) -> bool {
        let refused = self.window_sessions.denied.contains_key(&window);
        self.frames
            .conciliator
            .orders_view(self.clock.now())
            .iter()
            .any(|order| {
                order.window == window
                    && !order.given_up
                    && !matches!(order.wait, OrderWait::Over)
                    && Self::order_serves_step(&order.order, next)
                    && (refused
                        || !(matches!(order.wait, OrderWait::Unsent) && order.attempts == 0))
            })
    }
    /// Whether `order` is the conciliator's side of `next`: workspace orders
    /// serve the workspace step for their workspace, and frame orders serve
    /// output moves and the floating frame for their frame.
    fn order_serves_step(order: &Order, next: &Option<PlacementStep>) -> bool {
        match (order, next) {
            (Order::Workspace(order), Some(PlacementStep::MoveToWorkspace(workspace))) => {
                order == workspace
            }
            (Order::Frame(_), Some(PlacementStep::MoveToOutput(_))) => true,
            (Order::Frame(target), Some(PlacementStep::Frame(frame))) => target == frame,
            _ => false,
        }
    }

    /// Takes back the frame orders of the entries that ended.
    pub(super) fn withdraw_ended(&mut self, restore: &mut ActiveRestore) {
        let open = restore.run.placing();
        restore.placing.retain(|index, placing| {
            let keep = open.iter().any(|(open, _)| open == index);
            if !keep {
                self.window_sessions.denied.remove(&placing.window);
                if let Some(PlacementStep::Frame(target)) = placing.sent {
                    self.frames
                        .conciliator
                        .withdraw(placing.window, Order::Frame(target));
                }
            }
            keep
        });
    }

    /// Advances the restore outside the tick, where a start or a cancel stands whatever the
    /// window system answers: a failure is told here.
    pub(super) fn advance_restore_now(&mut self) {
        if let Err(error) = self.advance_restore() {
            crate::runtime::hud_controller::report(&self.localizer, &error);
            self.push_feedback(error.notice(&self.localizer));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn put_windows_back_remembers_a_saved_session_move() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("tessera.yml");
        std::fs::write(&config, "tiling-enabled: false\n").unwrap();
        let factory = Box::leak(Box::new(tessera_app_test_support::harness::Factory(
            Default::default(),
        )));
        let mut app = crate::wiring::session_helpers::scripted_session(config, factory);
        let id = WindowId::new(1);
        let first = app.state.window(id).unwrap().observed.frame;
        assert!(app.state.window(id).unwrap().model.initial.is_none());
        app.place(
            id,
            &PlacementStep::Frame(tessera_app_test_support::harness::OFF_PLAN_FRAME),
        )
        .map_err(EffectFailure::into_app_error)
        .unwrap();
        assert_eq!(
            app.state.window(id).unwrap().model.initial.map(|v| v.frame),
            first
        );
    }
}
