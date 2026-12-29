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

mod operations;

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
