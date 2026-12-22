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
//! * anything else ends as `unconfirmed` at the deadline, never as success.

use std::time::{Duration, Instant};

use crate::extensions::Feature;
use tessera_control::{
    ArrangementSnapshot, Expectation, MAX_MUTATE_BATCH, Request, Response, read_response,
};
use tessera_core::Session;
use tessera_core::commands::{Command, Effect};
use tessera_core::mcp::{Basis, Outcome, RejectCode, UnconfirmedReason, reject_code};
use tokio::sync::oneshot;

use crate::wiring::App;
mod facts;
mod replies;
use facts::missing_operation;
use replies::{
    failure, refused, rejected, send_outcome, session_answer, session_name, sync_reply, sync_result,
};

/// One request crossing from a listener thread to the GLib thread.
pub struct ControlJob {
    pub request: Request,
    /// The name that admitted the request, checked again against the live
    /// grants when the job runs. A mutation without one is refused
    /// (`PolicyDenied`); a read needs no check.
    pub grant: Option<&'static str>,
    pub deadline: Duration,
    pub reply: oneshot::Sender<Response>,
}

struct Pending {
    /// Empty: a policy-owned change, confirmed by the absence of divergence.
    expectations: Vec<Expectation>,
    due: Instant,
    /// Only a snapshot observed after the request can confirm it.
    observed_after: u64,
    reply: oneshot::Sender<Response>,
}

impl Pending {
    fn confirmed(&self, session: &App) -> bool {
        if session.observation_count() <= self.observed_after {
            return false;
        }
        if self.expectations.is_empty() {
            session.divergences().is_empty()
        } else {
            self.expectations.iter().all(|e| e.holds(session))
        }
    }
}

/// The mutations waiting for an observation.
#[derive(Default)]
pub struct PendingOps {
    pending: Vec<Pending>,
    last_arrangement_snapshot: Option<ArrangementSnapshot>,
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
            request,
            grant,
            deadline,
            reply,
        } = job;
        match request {
            // A mutation without the grant that admitted it has nothing to check
            // the live grants against: refused, never applied.
            Request::Mutate(_) if grant.is_none_or(|grant| !permits(grant)) => {
                send_outcome(session, reply, rejected(RejectCode::PolicyDenied));
            }
            Request::Mutate(command) => self.mutate(session, command, deadline, now, reply),
            // The grant of the batch does not grant the tools in it.
            Request::MutateBatch(steps)
                if grant.is_none_or(|grant| !permits(grant))
                    || steps.iter().any(|(tool, _)| !permits(tool)) =>
            {
                send_outcome(session, reply, rejected(RejectCode::PolicyDenied));
            }
            Request::MutateBatch(steps) => {
                let commands = steps.into_iter().map(|(_, command)| command).collect();
                self.mutate_batch(session, commands, deadline, now, reply)
            }
            Request::Reload => {
                let json = match session.reload_config() {
                    Ok(diagnostics) => serde_json::json!({
                        "ok": true,
                        "diagnostics": diagnostics.len(),
                    }),
                    Err(error) => failure(&error, error.message_id(), error.exit_status()),
                };
                let _ = reply.send(Response::Json(json));
            }
            Request::ReloadAccess => {
                session.reload_license();
                let json = match session.license_report() {
                    Some(license) => serde_json::json!({ "ok": true, "license": license }),
                    None => {
                        let error = crate::AppError::new(crate::message_ids::COMMAND_UNAVAILABLE);
                        failure(&error, error.message_id(), None)
                    }
                };
                let _ = reply.send(Response::Json(json));
            }
            Request::RunAction(action_id) => {
                let json = match session.execute_action(&action_id) {
                    Ok(()) => serde_json::json!({
                        "ok": true,
                        "action": action_id,
                    }),
                    Err(error) => {
                        let mut json = failure(&error, error.message_id(), error.exit_status());
                        json["action"] = action_id.into();
                        json
                    }
                };
                let _ = reply.send(Response::Json(json));
            }
            // No grant drives sync: a request carrying one was not admitted.
            Request::ReadSync
            | Request::SetSyncFolder(_)
            | Request::DisableSync
            | Request::SyncNow
            | Request::ResolveSyncConflict { .. }
                if grant.is_some() =>
            {
                send_outcome(session, reply, rejected(RejectCode::PolicyDenied));
            }
            // Reading and turning sync off stay free; writing the folder needs Pro.
            Request::SetSyncFolder(_) | Request::SyncNow | Request::ResolveSyncConflict { .. }
                if let Err(error) = session.require(Feature::CONFIG_SYNC) =>
            {
                let mut json = sync_reply(session, Err(&error));
                json["error_id"] = error.message_id().as_str().into();
                if let Some(status) = error.exit_status() {
                    json["exit_status"] = status.into();
                }
                let _ = reply.send(Response::Json(json));
            }
            Request::ReadSync => {
                let _ = reply.send(Response::Json(sync_reply(
                    session,
                    Ok::<(), std::convert::Infallible>(()),
                )));
            }
            Request::SetSyncFolder(folder) => {
                let result = session.set_sync_folder(std::path::Path::new(&folder));
                let _ = reply.send(Response::Json(sync_result(session, result)));
            }
            Request::DisableSync => {
                let result = session.disable_sync();
                let _ = reply.send(Response::Json(sync_result(session, result)));
            }
            Request::SyncNow => {
                let result = session.sync_now();
                let _ = reply.send(Response::Json(sync_result(session, result)));
            }
            Request::ResolveSyncConflict { key, take_remote } => {
                let result = session.resolve_sync_conflict(&key, take_remote);
                let _ = reply.send(Response::Json(sync_result(session, result)));
            }
            Request::ReadLayoutSuggestions => {
                let json = serde_json::json!({
                    "ok": true,
                    "outputs": session.layout_suggestion_report(),
                });
                let _ = reply.send(Response::Json(json));
            }
            Request::ApplyLayoutSuggestion(output) => {
                let json = match session.accept_layout_suggestion(&output) {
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
            Request::SelectCustomLayout(_) if grant.is_none_or(|grant| !permits(grant)) => {
                send_outcome(session, reply, rejected(RejectCode::PolicyDenied));
            }
            Request::SelectCustomLayout(key) => {
                let snapshot = ArrangementSnapshot::capture(
                    session.state(),
                    session.custom_layout().map(|active| active.key.clone()),
                );
                if select_custom_layout(session, &key, reply) {
                    self.remember(session, Some(snapshot));
                }
            }
            Request::RestoreLastArrangement if grant.is_none_or(|grant| !permits(grant)) => {
                send_outcome(session, reply, rejected(RejectCode::PolicyDenied));
            }
            Request::RestoreLastArrangement => self.restore_last_arrangement(session, reply),
            Request::ReadProfiles => {
                let _ = reply.send(Response::Json(session.profiles_report()));
            }
            Request::UseProfile(name) => {
                let json = match session.use_profile(name.as_deref()) {
                    Ok(()) => serde_json::json!({
                        "ok": true,
                        "active": session.active_profile().map(|name| name.as_str()),
                    }),
                    Err(error) => failure(&error, error.message_id(), error.exit_status()),
                };
                let _ = reply.send(Response::Json(json));
            }
            Request::SaveSession { name, replace } => {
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
                let _ = reply.send(session_answer(done.map(|()| serde_json::json!({}))));
            }
            Request::RestoreSession { name, launch } => {
                let done = session_name(&name).and_then(|name| {
                    let dir = session.sessions_dir()?.to_path_buf();
                    let launcher = session.session_launcher();
                    session.restore_window_session(&dir, &name, launcher.as_ref(), launch)
                });
                let _ = reply.send(session_answer(done.map(|()| serde_json::json!({}))));
            }
            Request::ReadSessions => {
                let _ = reply.send(session_answer(session.window_sessions_report()));
            }
            Request::DeleteSession { name, force } => {
                let done = session_name(&name).and_then(|name| {
                    session.delete_window_session(session.sessions_dir()?, &name, force)
                });
                let _ = reply.send(session_answer(done.map(|()| serde_json::json!({}))));
            }
            Request::RenameSession { from, to } => {
                let done = session_name(&from)
                    .and_then(|from| Ok((from, session_name(&to)?)))
                    .and_then(|(from, to)| {
                        session.rename_window_session(session.sessions_dir()?, &from, &to)
                    });
                let _ = reply.send(session_answer(done.map(|()| serde_json::json!({}))));
            }
            read => {
                // A receiver that went away has nobody to answer.
                let _ = reply.send(read_response(session, &read));
            }
        }
    }

    fn mutate(
        &mut self,
        session: &mut App,
        command: Command,
        deadline: Duration,
        now: Instant,
        reply: oneshot::Sender<Response>,
    ) {
        if session.resync_required() {
            return send_outcome(session, reply, rejected(RejectCode::ResyncRequired));
        }
        // A dry run on a copy: the core is pure, so it names the typed error
        // and the effects before anything reaches the backend.
        if let Err(error) = session.admit(&command) {
            return send_outcome(session, reply, refused(session, &error));
        }
        let mut scratch: Session = session.state().clone();
        let effects = match session.try_command(&mut scratch, command.clone()) {
            Ok(effects) => effects,
            Err(error) => {
                return send_outcome(session, reply, rejected(reject_code(&error)));
            }
        };
        // Turning tiling on where windows cannot be placed is refused by the
        // session (`apply_classified`): name the missing operation instead.
        let missing_tiling = session
            .state()
            .turns_tiling_on(&command)
            .then(|| session.missing_tiling_operations().first().copied())
            .flatten();
        if let Some(operation) = missing_operation(session, &effects).or(missing_tiling) {
            let facet = operation.as_str().to_owned();
            return send_outcome(session, reply, Outcome::Unsupported { facet });
        }
        // A saved preset or a layout chosen with tiling off moves no window but changes the session.
        if scratch == *session.state()
            && effects
                .iter()
                .all(|effect| matches!(effect, Effect::Noop | Effect::LeaveUntouched { .. }))
        {
            return send_outcome(session, reply, Outcome::NoChange);
        }
        let snapshot = ArrangementSnapshot::capture(
            session.state(),
            session.custom_layout().map(|active| active.key.clone()),
        );
        if session.apply(command).is_err() {
            return send_outcome(session, reply, rejected(RejectCode::BackendFailed));
        }
        self.remember(session, Some(snapshot));
        // From here the command is committed: a flush the backend fails leaves
        // the rest queued for the next tick, so the op still waits for its
        // observation. `rejected` would invite a resend, and a relative command
        // (ExpandMain, CycleLayout) would then apply twice.
        let _ = session.flush_effects();
        // A throw that returns the user later only visits the destination: its
        // activation is no steady state to wait for.
        let returns = effects
            .iter()
            .any(|effect| matches!(effect, Effect::ActivateWorkspaceAfter { .. }));
        self.pending.push(Pending {
            expectations: effects
                .iter()
                .filter_map(Expectation::from_effect)
                .filter(|e| !(returns && matches!(e, Expectation::ActiveWorkspace { .. })))
                .collect(),
            due: now + deadline,
            observed_after: session.observation_count(),
            reply,
        });
    }

    fn mutate_batch(
        &mut self,
        session: &mut App,
        commands: Vec<Command>,
        deadline: Duration,
        now: Instant,
        reply: oneshot::Sender<Response>,
    ) {
        if commands.len() > MAX_MUTATE_BATCH {
            return send_outcome(session, reply, rejected(RejectCode::InvalidArgument));
        }
        if commands.is_empty() {
            return send_outcome(session, reply, Outcome::NoChange);
        }
        if session.resync_required() {
            return send_outcome(session, reply, rejected(RejectCode::ResyncRequired));
        }
        let mut scratch: Session = session.state().clone();
        let mut all_effects = Vec::new();
        for command in &commands {
            let was_tiling = scratch.policy.tiling_enabled;
            if let Err(error) = session.admit(command) {
                let detail = Some(error.render(session.localizer()));
                return send_outcome(
                    session,
                    reply,
                    Outcome::Rejected {
                        code: RejectCode::Unavailable,
                        detail,
                    },
                );
            }
            let effects = match session.try_command(&mut scratch, command.clone()) {
                Ok(effects) => effects,
                Err(error) => {
                    return send_outcome(session, reply, rejected(reject_code(&error)));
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
        if scratch == *session.state()
            && all_effects
                .iter()
                .all(|effect| matches!(effect, Effect::Noop | Effect::LeaveUntouched { .. }))
        {
            return send_outcome(session, reply, Outcome::NoChange);
        }
        let snapshot = ArrangementSnapshot::capture(
            session.state(),
            session.custom_layout().map(|active| active.key.clone()),
        );
        for command in commands {
            if session.apply(command).is_err() {
                return send_outcome(session, reply, rejected(RejectCode::BackendFailed));
            }
        }
        self.remember(session, Some(snapshot));
        let _ = session.flush_effects();
        let returns = all_effects
            .iter()
            .any(|effect| matches!(effect, Effect::ActivateWorkspaceAfter { .. }));
        self.pending.push(Pending {
            expectations: all_effects
                .iter()
                .filter_map(Expectation::from_effect)
                .filter(|e| !(returns && matches!(e, Expectation::ActiveWorkspace { .. })))
                .collect(),
            due: now + deadline,
            observed_after: session.observation_count(),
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
            let outcome = if pending.confirmed(session) {
                Outcome::Confirmed {
                    basis: Basis::Backend,
                }
            } else if now >= pending.due {
                let diverged = pending.expectations.is_empty() && !session.divergences().is_empty();
                Outcome::Unconfirmed {
                    reason: if diverged {
                        UnconfirmedReason::Divergence
                    } else {
                        UnconfirmedReason::Timeout
                    },
                }
            } else {
                self.pending.push(pending);
                continue;
            };
            send_outcome(session, pending.reply, outcome);
        }
    }

    /// The nearest pending deadline, for the loop's sleep.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.pending.iter().map(|pending| pending.due).min()
    }

    /// The agents page's undo button: the same restore as the MCP tool, with no one to answer.
    pub fn undo_last_arrangement(&mut self, session: &mut App) {
        let (reply, _) = oneshot::channel();
        self.restore_last_arrangement(session, reply);
    }

    /// Keeps `snapshot` as the arrangement an undo puts back and tells the session how many
    /// the agents page can undo.
    fn remember(&mut self, session: &mut App, snapshot: Option<ArrangementSnapshot>) {
        session.set_agent_undo_count(usize::from(snapshot.is_some()));
        self.last_arrangement_snapshot = snapshot;
    }

    fn restore_last_arrangement(&mut self, session: &mut App, reply: oneshot::Sender<Response>) {
        if session.resync_required() {
            return send_outcome(session, reply, rejected(RejectCode::ResyncRequired));
        }
        let Some(snapshot) = self.last_arrangement_snapshot.take() else {
            return send_outcome(session, reply, rejected(RejectCode::InvalidArgument));
        };
        self.remember(session, None);
        let restore_tiling = if snapshot.tiling_enabled {
            Command::EnableTiling
        } else {
            Command::DisableTiling
        };
        let layout_ok = if let Some(key) = snapshot.custom_layout_key {
            session.select_custom_layout(&key).is_ok()
        } else {
            session
                .apply(Command::SelectLayout(snapshot.layout))
                .is_ok()
        };
        let ratio_ok = session
            .apply(Command::SetMainPaneRatio(snapshot.main_pane_ratio))
            .is_ok();
        let tiling_ok = session.apply(restore_tiling).is_ok();
        let outcome = if layout_ok && ratio_ok && tiling_ok {
            let _ = session.flush_effects();
            Outcome::Confirmed {
                basis: Basis::Backend,
            }
        } else {
            rejected(RejectCode::BackendFailed)
        };
        send_outcome(session, reply, outcome);
    }

    /// Ends every pending op as unconfirmed (shutdown, listener stopped).
    pub fn fail_all(&mut self, session: &App, reason: UnconfirmedReason) {
        for pending in std::mem::take(&mut self.pending) {
            send_outcome(session, pending.reply, Outcome::Unconfirmed { reason });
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
        let pending = std::mem::take(&mut self.pending).into_iter();
        for reply in pending
            .map(|pending| pending.reply)
            .chain(queued.into_iter().map(|job| job.reply))
        {
            let _ = reply.send(Response::Refused(refusal.clone()));
        }
    }
}

/// Activates a discovered custom layout. The script is read and the arrangement
/// is handed to it at once; the sidecar's geometry lands on a later tick, so the
/// answer is `confirmed`: Tessera owns which layout is active.
fn select_custom_layout(session: &mut App, key: &str, reply: oneshot::Sender<Response>) -> bool {
    if session.resync_required() {
        send_outcome(session, reply, rejected(RejectCode::ResyncRequired));
        return false;
    }
    if !session.available_custom_layouts().iter().any(|k| k == key) {
        send_outcome(session, reply, rejected(RejectCode::InvalidArgument));
        return false;
    }
    if session
        .custom_layout()
        .is_some_and(|active| active.key == key)
    {
        send_outcome(session, reply, Outcome::NoChange);
        return false;
    }
    let applied = session.select_custom_layout(key).is_ok();
    let outcome = if applied {
        Outcome::Confirmed {
            basis: Basis::Backend,
        }
    } else {
        rejected(RejectCode::Layout)
    };
    send_outcome(session, reply, outcome);
    applied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrangement_snapshot_captures_layout_and_tiling_state() {
        let session = Session::default();
        let snap = ArrangementSnapshot::capture(&session, None);
        assert_eq!(snap.layout, session.command_layout().layout);
        assert_eq!(snap.custom_layout_key, None);
        assert_eq!(snap.tiling_enabled, session.policy.tiling_enabled);

        let ops = PendingOps::default();
        assert!(ops.last_arrangement_snapshot().is_none());
    }
}
