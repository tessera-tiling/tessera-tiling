// SPDX-License-Identifier: GPL-3.0-or-later
//! The session side of the daemon control channel.
//!
//! A listener thread never touches the [`App`] (it is `Rc<RefCell<..>>`, not
//! `Send`): it queues a [`ControlJob`], and the GLib tick runs it here
//! ([`PendingOps`]), on the session's own thread. A read answers at once. A
//! mutation answers `confirmed` only from state that was *observed*:
//!
//! * a change the backend owns (sticky, workspace, focus, output) is confirmed by a
//!   backend snapshot taken after the request (`App::observation_count`);
//! * a change Tessera owns (layout, main pane, tiling) is confirmed by such a snapshot once
//!   every custom layout has answered and the windows it arranged stand on the plan;
//! * anything else ends as `unconfirmed` at the deadline, never as success.

use std::time::{Duration, Instant};

use crate::extensions::Feature;
use tessera_control::{
    ArrangementSnapshot, Expectation, MAX_MUTATE_BATCH, Request, Response, read_response,
};
use tessera_core::Session;
use tessera_core::commands::Effect;
use tessera_core::mcp::{Basis, Outcome, RejectCode, UnconfirmedReason, reject_code};
use tessera_i18n::ids;
use tokio::sync::oneshot;

use crate::wiring::App;
mod facts;
mod pending;
mod replies;
mod undo;
use facts::{Mutation, missing_operation};
use pending::Pending;
use replies::{
    failure, known_outputs, one_layout_for_all, refused, rejected, send_answer, send_outcome,
    session_answer, session_name, sync_reply, sync_result, unconfirmed,
};

fn session_file_answer(session: &mut App, done: Result<(), crate::AppError>) -> Response {
    session_answer(done.map(|()| {
        session.record_preferences_change(tessera_ui::SessionChange::Values);
        serde_json::json!({})
    }))
}

/// One request crossing from a listener thread to the GLib thread.
pub struct ControlJob {
    pub number: Option<u64>,
    pub request: Request,
    pub deadline: Duration,
    pub reply: oneshot::Sender<Response>,
}
struct PendingLocalSwap {
    action: String,
    result: crate::wiring::ControlSwapResult,
    due: Instant,
    reply: oneshot::Sender<Response>,
}

/// The mutations waiting for an observation.
#[derive(Default)]
pub struct PendingOps {
    pending: Vec<Pending>,
    local_swaps: Vec<PendingLocalSwap>,
    last_arrangement_snapshot: Option<ArrangementSnapshot>,
    layout_call: Option<u64>,
}

impl PendingOps {
    /// Returns the most recently captured arrangement snapshot, if any.
    #[must_use]
    pub fn last_arrangement_snapshot(&self) -> Option<&ArrangementSnapshot> {
        self.last_arrangement_snapshot.as_ref()
    }

    /// Runs one job on the session: reads answer now, mutations apply and
    /// either answer now (rejected, unsupported, no change) or wait. `permits`
    /// answers for the live grants: a job queued before a revoke is refused,
    /// not applied.
    pub fn submit(
        &mut self,
        session: &mut App,
        permits: &dyn Fn(&str) -> bool,
        job: ControlJob,
        now: Instant,
    ) {
        let ControlJob {
            number,
            request,
            deadline,
            reply,
        } = job;
        match request {
            Request::Read(read) => {
                let _ = reply.send(read_response(session, &read));
            }
            Request::Agent(agent) => {
                use tessera_control::AgentRequest;
                let (tool, mutation) = match agent {
                    AgentRequest::Mutate { tool, command } => {
                        (tool, Mutation::Commands(vec![command]))
                    }
                    AgentRequest::MutateBatch(steps) => {
                        if steps.iter().any(|(tool, _)| !permits(tool)) {
                            return send_outcome(
                                session,
                                reply,
                                rejected(RejectCode::PolicyDenied),
                            );
                        }
                        (
                            "apply_batch",
                            Mutation::Commands(
                                steps.into_iter().map(|(_, command)| command).collect(),
                            ),
                        )
                    }
                    AgentRequest::SelectCustomLayout(key) => {
                        ("select_custom_layout", Mutation::Custom(key))
                    }
                    AgentRequest::RestoreLastArrangement => {
                        ("restore_last_arrangement", Mutation::Restore)
                    }
                };
                if !permits(tool) {
                    return send_outcome(session, reply, rejected(RejectCode::PolicyDenied));
                }
                self.commit(session, mutation, deadline, now, reply, number);
            }
            Request::Local(local)
                if !matches!(
                    local,
                    tessera_control::LocalRequest::ReadSync
                        | tessera_control::LocalRequest::ReadSessions
                        | tessera_control::LocalRequest::ReadProfiles
                        | tessera_control::LocalRequest::ReadLayoutSuggestions
                ) && session.end_monitor_wait().is_err() =>
            {
                send_outcome(session, reply, rejected(RejectCode::ResyncRequired))
            }
            Request::Local(local) => match local {
                tessera_control::LocalRequest::Reload => {
                    let json = match session.reload_config() {
                        Ok(diagnostics) => serde_json::json!({
                            "ok": true,
                            "diagnostics": diagnostics.len(),
                        }),
                        Err(error) => failure(&error, error.message_id(), error.exit_status()),
                    };
                    let _ = reply.send(Response::Json(json));
                }
                tessera_control::LocalRequest::ReloadAccess => {
                    session.reload_license();
                    let json = match session.license_report() {
                        Some(license) => serde_json::json!({ "ok": true, "license": license }),
                        None => {
                            let error =
                                crate::AppError::new(crate::message_ids::COMMAND_UNAVAILABLE);
                            failure(&error, error.message_id(), None)
                        }
                    };
                    let _ = reply.send(Response::Json(json));
                }
                tessera_control::LocalRequest::RunAction(action_id) => {
                    let json =
                        match session
                            .execute_control_action(&action_id)
                            .inspect_err(|error| {
                                if !error.is_swap() {
                                    session.notify_room_error(error);
                                }
                            }) {
                            Ok(Some(result)) => {
                                self.local_swaps.push(PendingLocalSwap {
                                    action: action_id,
                                    result,
                                    due: now + deadline,
                                    reply,
                                });
                                return;
                            }
                            Ok(None) => serde_json::json!({ "ok": true, "action": action_id }),
                            Err(error) => {
                                let text = if error.is_swap() {
                                    error.render(session.localizer())
                                } else {
                                    error.to_string()
                                };
                                let mut json =
                                    failure(&text, error.message_id(), error.exit_status());
                                json["action"] = action_id.into();
                                json
                            }
                        };
                    let _ = reply.send(Response::Json(json));
                }
                // Reading and turning sync off stay free; writing the folder needs Pro.
                tessera_control::LocalRequest::SetSyncFolder(_)
                | tessera_control::LocalRequest::SyncNow
                | tessera_control::LocalRequest::ResolveSyncConflict { .. }
                    if let Err(error) = session.require(Feature::CONFIG_SYNC) =>
                {
                    let mut json = sync_reply(session, Err(&error));
                    json["error_id"] = error.message_id().as_str().into();
                    if let Some(status) = error.exit_status() {
                        json["exit_status"] = status.into();
                    }
                    let _ = reply.send(Response::Json(json));
                }
                tessera_control::LocalRequest::ReadSync => {
                    let _ = reply.send(Response::Json(sync_reply(
                        session,
                        Ok::<(), std::convert::Infallible>(()),
                    )));
                }
                tessera_control::LocalRequest::SetSyncFolder(folder) => {
                    let result = session.set_sync_folder(std::path::Path::new(&folder));
                    let _ = reply.send(Response::Json(sync_result(session, result)));
                }
                tessera_control::LocalRequest::DisableSync => {
                    let result = session.disable_sync();
                    let _ = reply.send(Response::Json(sync_result(session, result)));
                }
                tessera_control::LocalRequest::SyncNow => {
                    let result = session.sync_now();
                    let _ = reply.send(Response::Json(sync_result(session, result)));
                }
                tessera_control::LocalRequest::ResolveSyncConflict { key, take_remote } => {
                    let result = session.resolve_sync_conflict(&key, take_remote);
                    let _ = reply.send(Response::Json(sync_result(session, result)));
                }
                tessera_control::LocalRequest::ReadLayoutSuggestions => {
                    let json = serde_json::json!({
                        "ok": true,
                        "outputs": session.layout_suggestion_report(),
                    });
                    let _ = reply.send(Response::Json(json));
                }
                tessera_control::LocalRequest::ApplyLayoutSuggestion(output) => {
                    let json = match session
                        .accept_layout_suggestion(&output)
                        .inspect_err(|error| session.notify_room_error(error))
                    {
                        Ok(true) => serde_json::json!({ "ok": true }),
                        Ok(false) => serde_json::json!({
                            "ok": false,
                            "error": format!("no pending layout suggestion for {output}"),
                        }),
                        Err(error) => serde_json::json!({
                            "ok": false,
                            "error": error.to_string(),
                        }),
                    };
                    let _ = reply.send(Response::Json(json));
                }
                tessera_control::LocalRequest::ReadProfiles => {
                    let _ = reply.send(Response::Json(session.profiles_report()));
                }
                tessera_control::LocalRequest::UseProfile(name) => {
                    let json = match session.use_profile(name.as_deref()) {
                        Ok(()) => serde_json::json!({
                            "ok": true,
                            "active": session.active_profile().map(|name| name.as_str()),
                        }),
                        Err(error) => failure(&error, error.message_id(), error.exit_status()),
                    };
                    let _ = reply.send(Response::Json(json));
                }
                tessera_control::LocalRequest::SaveSession { name, replace } => {
                    let saved_at_unix = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |elapsed| elapsed.as_secs());
                    let done = session_name(&name).and_then(|name| {
                        session.save_window_session(
                            session.sessions_dir()?,
                            name,
                            replace,
                            saved_at_unix,
                        )
                    });
                    let _ = reply.send(session_file_answer(session, done));
                }
                tessera_control::LocalRequest::RestoreSession { name, launch } => {
                    let done = session_name(&name).and_then(|name| {
                        let dir = session.sessions_dir()?.to_path_buf();
                        let launcher = session.session_launcher();
                        session.restore_window_session(&dir, &name, launcher, launch)
                    });
                    let _ = reply.send(session_answer(done.map(|()| serde_json::json!({}))));
                }
                tessera_control::LocalRequest::ReadSessions => {
                    let _ = reply.send(session_answer(session.window_sessions_report()));
                }
                tessera_control::LocalRequest::DeleteSession { name, force } => {
                    let done = session_name(&name).and_then(|name| {
                        let dir = session.sessions_dir()?.to_path_buf();
                        session.delete_window_session(&dir, &name, force)
                    });
                    let _ = reply.send(session_file_answer(session, done));
                }
                tessera_control::LocalRequest::RenameSession { from, to } => {
                    let done = session_name(&from)
                        .and_then(|from| Ok((from, session_name(&to)?)))
                        .and_then(|(from, to)| {
                            let dir = session.sessions_dir()?.to_path_buf();
                            session.rename_window_session(&dir, &from, &to)
                        });
                    let _ = reply.send(session_file_answer(session, done));
                }
            },
        }
    }

    /// Decides and applies every mutation: a dry run on a copy names the refusal or
    /// `no_change` before anything reaches the backend, and what applies waits for an observation.
    fn commit(
        &mut self,
        session: &mut App,
        mutation: Mutation,
        deadline: Duration,
        now: Instant,
        reply: oneshot::Sender<Response>,
        number: Option<u64>,
    ) {
        if session.resync_required() {
            return send_outcome(session, reply, rejected(RejectCode::ResyncRequired));
        }
        if matches!(mutation, Mutation::Custom(_) | Mutation::Restore)
            && let Err(error) = session.allow_arrangement()
        {
            return send_outcome(session, reply, refused(session, &error));
        }
        if session.end_monitor_wait().is_err() {
            return send_outcome(session, reply, rejected(RejectCode::ResyncRequired));
        }
        let restoring = matches!(mutation, Mutation::Restore);
        let undo = self
            .last_arrangement_snapshot
            .as_ref()
            .filter(|_| restoring)
            .map(|snapshot| session.undo_for_current_profile(snapshot));
        let in_part = undo
            .as_ref()
            .is_some_and(|snapshot| snapshot.keeps_later_changes(session.state()));
        let (commands, custom) = match mutation {
            Mutation::Commands(commands) if commands.len() > MAX_MUTATE_BATCH => {
                return send_outcome(session, reply, rejected(RejectCode::InvalidArgument));
            }
            Mutation::Commands(commands) => (commands, None),
            Mutation::Custom(key) if !session.available_custom_layouts().contains(&key) => {
                return send_outcome(session, reply, rejected(RejectCode::InvalidArgument));
            }
            Mutation::Custom(key) => (vec![], Some(key)),
            Mutation::Restore => (
                undo.as_ref()
                    .map(|snapshot| snapshot.commands(session.state()))
                    .unwrap_or_default(),
                None,
            ),
        };
        if let Some(operation) = commands
            .iter()
            .find_map(|cmd| facts::missing_for_command(session, cmd))
        {
            return send_outcome(
                session,
                reply,
                Outcome::Unsupported {
                    facet: operation.as_str().to_owned(),
                },
            );
        }
        let mut scratch: Session = session.state().clone();
        let mut all_effects = Vec::new();
        for command in &commands {
            if let Some(refusal) = one_layout_for_all(session, command) {
                return send_outcome(session, reply, refusal);
            }
            let was_tiling = scratch.policy.tiling_enabled;
            if let Err(error) = session.admit(command) {
                return send_outcome(session, reply, refused(session, &error));
            }
            let effects = match session.run_command(&mut scratch, command.clone()) {
                Ok(effects) => effects,
                Err(error) => {
                    let outcome = Outcome::Rejected {
                        code: reject_code(&error),
                        detail: known_outputs(session, command, &error),
                    };
                    return send_outcome(session, reply, outcome);
                }
            };
            let turns_tiling_on = scratch.policy.tiling_enabled && !was_tiling;
            let missing_tiling = turns_tiling_on
                .then(|| session.missing_tiling_operations().first().copied())
                .flatten();
            if let Some(operation) = missing_operation(session, &effects).or(missing_tiling) {
                let facet = operation.as_str().to_owned();
                return send_outcome(session, reply, Outcome::Unsupported { facet });
            }
            all_effects.extend(effects);
        }
        // The stored choice can name a layout that is not loaded: selecting it loads it.
        let in_force = custom.as_deref().is_none_or(|key| {
            session
                .custom_layout_of(scratch.command_output())
                .is_some_and(|layout| layout.key == key)
        });
        if let Some(key) = &custom {
            scratch.set_layout_choice(
                scratch.command_output(),
                tessera_core::model::LayoutChoice::Custom(key.clone()),
            );
        }
        if let Some(snapshot) = &undo {
            snapshot.restore_hidden(&mut scratch);
        }
        if scratch == *session.state()
            && in_force
            && (restoring
                || all_effects.iter().all(|e| {
                    matches!(
                        e,
                        Effect::LeaveUntouched { .. } | Effect::KeepCrowded { .. }
                    )
                }))
        {
            if restoring {
                self.remember(session, None);
            }
            return send_answer(session, reply, Outcome::NoChange, in_part);
        }
        let before = session.state().clone();
        let applied = match &undo {
            Some(snapshot) => session.restore_arrangement(snapshot),
            _ => session.apply_control_commands(commands, custom.as_deref()),
        };
        if let Err(code) = applied {
            return send_outcome(session, reply, rejected(code));
        }
        if restoring {
            self.remember(session, None);
        } else {
            self.remember_change(session, before, number);
        }
        // From here the command is committed: a flush the backend fails leaves
        // the rest queued for the next tick, so the op still waits for its
        // observation. `rejected` would invite a resend, and a relative command
        // (ExpandMain, CycleLayout) would then apply twice.
        let _ = session.flush_effects();
        // A custom layout, an undo and a new evaluation of the windows arrange every output.
        let everywhere =
            restoring || custom.is_some() || all_effects.contains(&Effect::ReevaluateWindows);
        let arranged: Vec<_> = if everywhere {
            session.state().tiled_outputs()
        } else {
            all_effects
                .iter()
                .filter_map(|effect| match effect {
                    Effect::ApplyFrames { output, .. }
                    | Effect::Retile { output }
                    | Effect::ForwardToCustomLayout { output, .. } => Some(*output),
                    _ => None,
                })
                .collect()
        };
        let crowded = all_effects.iter().any(
            |effect| matches!(effect, Effect::KeepCrowded { output } if !arranged.contains(output)),
        );
        // A throw that returns the user later only visits the destination: its
        // activation is no steady state to wait for.
        let returns = all_effects
            .iter()
            .any(|effect| matches!(effect, Effect::ActivateWorkspaceAfter { .. }));
        self.pending.push(Pending {
            expectations: all_effects
                .iter()
                .filter_map(Expectation::from_effect)
                .filter(|e| !(returns && matches!(e, Expectation::ActiveWorkspace { .. })))
                .collect(),
            arranged,
            crowded,
            due: now + deadline,
            observed_after: session.observation_count(),
            in_part,
            script_refusal: session.pending_control_swap(),
            reply,
        });
    }

    /// Answers every op the session's latest observation settles, and every
    /// op whose deadline passed. Call right after each reconcile.
    pub fn evaluate(&mut self, session: &App, now: Instant) {
        for pending in std::mem::take(&mut self.pending) {
            // Nobody waits for it any more: discard instead of tracking it.
            if pending.reply.is_closed() {
                continue;
            }
            // A script that failed is not run again on its own: the answer does not wait.
            let failure = pending
                .observed(session)
                .then(|| session.custom_layout_failure(pending.arranged()))
                .flatten();
            let script_refusal = pending.script_refusal.as_ref().and_then(|result| {
                result
                    .borrow()
                    .as_ref()
                    .and_then(|answer| answer.as_ref().err().cloned())
            });
            let outcome = if let Some(error) = script_refusal {
                Outcome::Rejected {
                    code: RejectCode::Layout,
                    detail: error.render_cause(session.localizer()),
                }
            } else if let Some(failure) = failure {
                Outcome::Unconfirmed {
                    reason: UnconfirmedReason::Divergence,
                    windows: pending.diverged(session),
                    detail: Some(failure.to_owned()),
                }
            } else if pending.crowded && pending.confirmed(session) {
                let detail = session.localizer().text(ids::ERROR_CONTROL_STORED_NO_ROOM);
                Outcome::Unconfirmed {
                    reason: UnconfirmedReason::Divergence,
                    windows: Vec::new(),
                    detail: Some(detail),
                }
            } else if pending.confirmed(session) {
                Outcome::Confirmed {
                    basis: Basis::Backend,
                }
            } else if now >= pending.due {
                let windows = pending.diverged(session);
                Outcome::Unconfirmed {
                    reason: if windows.is_empty() {
                        UnconfirmedReason::Timeout
                    } else {
                        UnconfirmedReason::Divergence
                    },
                    windows,
                    detail: None,
                }
            } else {
                self.pending.push(pending);
                continue;
            };
            send_answer(session, pending.reply, outcome, pending.in_part);
        }
        for pending in std::mem::take(&mut self.local_swaps) {
            if pending.reply.is_closed() {
                continue;
            }
            let answer = pending.result.borrow().clone();
            let response = match answer {
                Some(Ok(())) => serde_json::json!({"ok": true, "action": pending.action}),
                Some(Err(error)) => {
                    serde_json::json!({"ok": false, "action": pending.action, "error": error.render(session.localizer()), "error_id": error.message_id().as_str()})
                }
                None if now >= pending.due => {
                    serde_json::json!({"ok": false, "action": pending.action, "error": session.localizer().text("error-app-operation-confirmation-timeout")})
                }
                None => {
                    self.local_swaps.push(pending);
                    continue;
                }
            };
            let _ = pending.reply.send(Response::Json(response));
        }
    }

    /// The nearest pending deadline, for the loop's sleep.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.pending
            .iter()
            .map(|pending| pending.due)
            .chain(self.local_swaps.iter().map(|pending| pending.due))
            .min()
    }

    /// The agents page's undo button: the same restore as the MCP tool, with no one to answer.
    pub fn undo_last_arrangement(&mut self, session: &mut App) {
        let (reply, _) = oneshot::channel();
        self.commit(
            session,
            Mutation::Restore,
            Duration::ZERO,
            Instant::now(),
            reply,
            None,
        );
    }

    /// Ends every pending op as unconfirmed (shutdown, listener stopped).
    pub fn fail_all(&mut self, session: &App, reason: UnconfirmedReason) {
        for pending in std::mem::take(&mut self.pending) {
            send_answer(session, pending.reply, unconfirmed(reason), pending.in_part);
        }
        for pending in std::mem::take(&mut self.local_swaps) {
            let _ = pending.reply.send(Response::Json(serde_json::json!({"ok": false, "action": pending.action, "error": session.localizer().text("error-app-operation-confirmation-timeout")})));
        }
    }

    /// Answers every pending op, and `queued` without running them, with the refusal `error`.
    pub fn refuse_all(
        &mut self,
        session: &App,
        queued: impl IntoIterator<Item = ControlJob>,
        error: &crate::AppError,
    ) {
        let refusal = refused(session, error);
        for pending in std::mem::take(&mut self.local_swaps) {
            let _ = pending.reply.send(Response::Json(serde_json::json!({"ok": false, "action": pending.action, "error": error.render(session.localizer())})));
        }
        let pending = std::mem::take(&mut self.pending).into_iter();
        for reply in pending
            .map(|pending| pending.reply)
            .chain(queued.into_iter().map(|job| job.reply))
        {
            let _ = reply.send(Response::Refused(refusal.clone()));
        }
    }
}

#[cfg(test)]
#[test]
fn shortcuts_panel_local_command_opens_without_a_window_operation() {
    let (_dir, mut app) = crate::wiring::session_helpers::session_with_config("");
    let (reply, mut result) = oneshot::channel();
    let job = ControlJob {
        number: None,
        request: Request::Local(tessera_control::LocalRequest::RunAction(
            "show-shortcuts".into(),
        )),
        deadline: Duration::from_secs(1),
        reply,
    };
    PendingOps::default().submit(&mut app, &|_| true, job, Instant::now());
    assert!(matches!(result.try_recv(), Ok(Response::Json(value)) if value["ok"] == true));
    assert!(app.panel_requested());
}
