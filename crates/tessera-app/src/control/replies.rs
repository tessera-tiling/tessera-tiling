// SPDX-License-Identifier: GPL-3.0-or-later
//! The answers the control channel sends back: JSON replies of reads and sync, and the
//! outcome of a mutation with the state view after it.

use tessera_control::{Response, StateView};
use tessera_core::mcp::{Outcome, RejectCode, UnconfirmedReason};
use tessera_core::model::ArrangementMode;
use tessera_core::{Command, CoreError};
use tokio::sync::oneshot;

use crate::wiring::{App, SyncError};

/// A sync request's answer: whether it worked, and the sync state after it.
pub(super) fn sync_reply(
    session: &App,
    result: Result<(), impl std::fmt::Display>,
) -> serde_json::Value {
    let mut json = serde_json::json!({ "ok": result.is_ok(), "sync": session.sync_report() });
    if let Err(error) = result {
        json["error"] = serde_json::Value::String(error.to_string());
    }
    json
}

/// [`sync_reply`] with the catalog id of a failed sync step.
pub(super) fn sync_result(session: &App, result: Result<(), SyncError>) -> serde_json::Value {
    let id = result.as_ref().err().map(SyncError::message_id);
    let mut json = sync_reply(session, result);
    if let Some(id) = id {
        json["error_id"] = id.as_str().into();
    }
    json
}

/// The reply to a failed request, with the exit status an extension gave it, when one did.
pub(super) fn failure(
    error: &dyn std::fmt::Display,
    id: tessera_i18n::Message,
    status: Option<u8>,
) -> serde_json::Value {
    let mut json =
        serde_json::json!({ "ok": false, "error": error.to_string(), "error_id": id.as_str() });
    if let Some(status) = status {
        json["exit_status"] = status.into();
    }
    json
}

/// `name` as a session name, or `error-session-name`.
pub(super) fn session_name(
    name: &str,
) -> Result<tessera_core::saved_session::SessionName, crate::AppError> {
    tessera_core::saved_session::SessionName::new(name)
        .map_err(|_| crate::AppError::new(tessera_i18n::ids::ERROR_SESSION_NAME))
}

/// `{"ok": true}` with the fields of `answer`, or `{"ok": false}` with the error.
pub(super) fn session_answer(answer: Result<serde_json::Value, crate::AppError>) -> Response {
    Response::Json(match answer {
        Ok(mut fields) => {
            fields["ok"] = serde_json::Value::Bool(true);
            fields
        }
        Err(error) => failure(&error, error.message_id(), error.exit_status()),
    })
}

pub(super) fn rejected(code: RejectCode) -> Outcome {
    Outcome::Rejected { code, detail: None }
}

pub(super) fn unconfirmed(reason: UnconfirmedReason) -> Outcome {
    Outcome::Unconfirmed {
        reason,
        windows: Vec::new(),
        detail: None,
    }
}

/// The ids a request can name when it named an output that does not exist.
pub(super) fn known_outputs(session: &App, command: &Command, error: &CoreError) -> Option<String> {
    if crate::wiring::is_swap(command)
        && let CoreError::ExchangeRefused(refusal) = error
    {
        return session
            .swap_error(refusal)
            .render_cause(session.localizer());
    }
    let CoreError::UnknownOutput(_) = error else {
        return None;
    };
    let ids: Vec<_> = session
        .state()
        .outputs
        .iter()
        .map(|output| output.id.raw().to_string())
        .collect();
    Some(format!("list_outputs: {}", ids.join(", ")))
}

/// Refuses a command that names one output while every output shares one layout: it would
/// change the outputs it does not name too.
pub(super) fn one_layout_for_all(session: &App, command: &Command) -> Option<Outcome> {
    let Command::OnOutput { output, .. } = command else {
        return None;
    };
    let state = session.state();
    let shared = state.policy.arrangement == ArrangementMode::Shared
        && state.output(*output).is_some()
        && state.tiled_outputs().iter().any(|other| other != output);
    shared.then(|| Outcome::Rejected {
        code: RejectCode::InvalidArgument,
        detail: Some(session.localizer().text("ui-action-arrangement-shared")),
    })
}

/// The refusal of a request the licence does not allow, worded for the session's language.
pub(super) fn refused(session: &App, error: &crate::AppError) -> Outcome {
    Outcome::Rejected {
        code: RejectCode::Unavailable,
        detail: Some(error.render(session.localizer())),
    }
}

fn state_view(session: &App) -> StateView {
    StateView::new(session.state())
}

pub(super) fn send_outcome(session: &App, reply: oneshot::Sender<Response>, outcome: Outcome) {
    send_answer(session, reply, outcome, false);
}

/// `send_outcome` for a change that can be an undo `in_part`: it left what was changed after the
/// agent, and the answer says so.
pub(super) fn send_answer(
    session: &App,
    reply: oneshot::Sender<Response>,
    outcome: Outcome,
    in_part: bool,
) {
    let answer = if in_part {
        Response::UndoneInPart
    } else {
        Response::Mutation
    };
    let _ = reply.send(answer(outcome, state_view(session)));
}
