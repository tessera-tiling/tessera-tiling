// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Every state operation the KWin client dispatches (focus, workspace activate/move,
//! sticky, maximize, unmaximize, minimize) reports a refusal and a timeout as a failure, never
//! as `Applied`. The geometry path has its own tests in `contract.rs`.
//!
//! Like `contract.rs`, these claim a well-known name on the session bus, so they run only
//! inside the private bus of the `all` live session (or `dbus`).

use std::time::Duration;
use tessera_backend_bridge::{
    submit_activate_workspace, submit_focus, submit_maximize, submit_minimize,
    submit_move_to_workspace, submit_sticky,
};
use tessera_backend_kwin::fake_script::transport;

use tessera_backend::operation::{DiagnosticCode, OperationId, OperationResult};
use tessera_backend_bridge::IpcFault;
use tessera_core::WorkspaceId;
use tessera_core::layout::WindowId;

use tessera_backend_kwin::error::KWinIpcError;
use tessera_backend_kwin::protocol::{KWinResponse, OperationReply};
use tessera_backend_kwin::{KWinIpcClient, Timeouts};

use crate::fake_script;

use fake_script::{Daemon, QUICK, Script, answer, page, window};

const ANNOUNCED: [&str; 4] = [
    "focus_window",
    "activate_workspace",
    "move_window_to_workspace",
    "set_window_state",
];

/// What a state operation came to, with the payload erased.
#[derive(Debug, PartialEq)]
enum Verdict {
    Applied,
    Denied(DiagnosticCode),
    Unsupported(DiagnosticCode),
    Partial(DiagnosticCode),
    Failed(KWinIpcError),
    Other,
}

fn verdict<T>(result: Result<OperationResult<T>, KWinIpcError>) -> Verdict {
    match result {
        Ok(result) if result.is_applied() => Verdict::Applied,
        Ok(OperationResult::Denied { reason }) => Verdict::Denied(reason),
        Ok(OperationResult::Unsupported { reason }) => Verdict::Unsupported(reason),
        Ok(OperationResult::Partial { detail, .. }) => Verdict::Partial(detail),
        Ok(_) => Verdict::Other,
        Err(error) => Verdict::Failed(error),
    }
}

type Call = fn(&std::sync::Arc<KWinIpcClient>, u64, OperationId) -> Verdict;

/// One entry per state operation of the client.
fn ops() -> [(&'static str, Call); 7] {
    [
        ("focus", |c, e, id| {
            verdict(submit_focus(&mut transport(c), e, id, WindowId::new(7)))
        }),
        ("activate_workspace", |c, e, id| {
            verdict(submit_activate_workspace(
                &mut transport(c),
                e,
                id,
                WorkspaceId::new(2),
            ))
        }),
        ("move_to_workspace", |c, e, id| {
            verdict(submit_move_to_workspace(
                &mut transport(c),
                e,
                id,
                WindowId::new(7),
                WorkspaceId::new(2),
            ))
        }),
        ("sticky", |c, e, id| {
            verdict(submit_sticky(
                &mut transport(c),
                e,
                id,
                WindowId::new(7),
                true,
            ))
        }),
        ("maximize", |c, e, id| {
            verdict(submit_maximize(
                &mut transport(c),
                e,
                id,
                WindowId::new(7),
                true,
            ))
        }),
        ("unmaximize", |c, e, id| {
            verdict(submit_maximize(
                &mut transport(c),
                e,
                id,
                WindowId::new(7),
                false,
            ))
        }),
        ("minimize", |c, e, id| {
            verdict(submit_minimize(&mut transport(c), e, id, WindowId::new(7)))
        }),
    ]
}

/// One snapshot of the current session: what a `Hello` demands before any mutation.
fn resync(client: &KWinIpcClient, script: &Script, epoch: u64) {
    let thread = answer(script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
    });
    client.fetch_snapshot().expect("a snapshot of the session");
    thread.join().expect("the script thread ends");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_state_operation_reports_a_refusal_as_failure_never_applied() {
    for (op, call) in ops() {
        let Some(daemon) = Daemon::start(QUICK) else {
            return;
        };
        let script = crate::fake_script::connect_script();
        let epoch = script.hello_announcing(&ANNOUNCED);
        resync(&daemon.client, &script, epoch);

        // One scripted answer per request, ids 1..=4, in order.
        let mut answers = vec![
            KWinResponse::OperationOutcome(OperationReply::Denied {
                operation_id: 1,
                reason: "no".to_owned(),
            }),
            KWinResponse::OperationOutcome(OperationReply::Unsupported {
                operation_id: 2,
                reason: "no".to_owned(),
            }),
            KWinResponse::Refused {
                reason: "unknown window".to_owned(),
            },
            KWinResponse::OperationOutcome(OperationReply::Error {
                operation_id: 4,
                message: "boom".to_owned(),
            }),
        ]
        .into_iter();
        let thread = answer(&script, epoch, 4, move |_| {
            answers.next().expect("one answer per round")
        });
        let run = |id: u64| call(&daemon.client, epoch, OperationId(id));
        let denied = Verdict::Denied(DiagnosticCode::RequestFailed);
        assert_eq!(run(1), denied, "{op}: denied");
        assert_eq!(
            run(2),
            Verdict::Unsupported(DiagnosticCode::CapabilityUnavailable),
            "{op}: unsupported"
        );
        assert_eq!(run(3), denied, "{op}: refused frame");
        assert_eq!(
            run(4),
            Verdict::Failed(KWinIpcError::Fault(IpcFault::Serialization(
                "boom".to_owned()
            ))),
            "{op}: error"
        );
        thread.join().expect("the script thread ends");
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_state_operation_reports_a_timeout_as_an_unknown_outcome_never_applied() {
    for (op, call) in ops() {
        let Some(daemon) = Daemon::start(Timeouts {
            command: Duration::from_millis(200),
            ..QUICK
        }) else {
            return;
        };
        let script = crate::fake_script::connect_script();
        let epoch = script.hello_announcing(&ANNOUNCED);
        resync(&daemon.client, &script, epoch);
        // Nobody polls, so nobody answers: the script may still apply it, so the outcome is unknown.
        assert_eq!(
            call(&daemon.client, epoch, OperationId::FIRST),
            Verdict::Partial(DiagnosticCode::ConfirmationTimeout),
            "{op}"
        );
        assert!(
            !daemon.client.is_connected(),
            "{op}: the session is dropped"
        );
    }
}
