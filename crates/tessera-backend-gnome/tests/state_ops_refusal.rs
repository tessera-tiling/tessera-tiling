// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Every state operation the GNOME client dispatches (focus, workspace activate/move,
//! sticky, maximize, unmaximize, minimize) reports a refusal and a timeout as a failure, never
//! as `Applied`. The geometry path has its own tests in `tests/gnome/`.

use crate::support;
use tessera_backend_bridge::{
    submit_activate_workspace, submit_focus, submit_maximize, submit_minimize,
    submit_move_to_workspace, submit_sticky,
};
use tessera_backend_gnome::doubles::transport::submitted;

use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::thread;

use support::MockPeerVerifier;
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::operation::{DiagnosticCode, OperationId, OperationResult};
use tessera_backend_bridge::IpcFault;
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::doubles::peer::ack_handshake;
use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::protocol::{
    GnomeCommand, GnomeResponse, OperationReply, REASON_EXTENSION_DISABLED, REASON_STALE_EPOCH,
    REASON_WINDOW_NOT_FOUND, REASON_WORKSPACE_NOT_FOUND,
};
use tessera_backend_gnome::transport::{UnixTransport, read_frame, write_frame};
use tessera_core::WorkspaceId;
use tessera_core::layout::WindowId;

/// What a state operation came to, with the payload erased.
#[derive(Debug, PartialEq)]
enum Verdict {
    Applied,
    Denied(DiagnosticCode),
    Unsupported(DiagnosticCode),
    Partial {
        observed: bool,
        detail: DiagnosticCode,
    },
    Failed(GnomeIpcError),
    Other,
}

fn verdict<T>(result: Result<OperationResult<T>, GnomeIpcError>) -> Verdict {
    match result {
        Ok(result) if result.is_applied() => Verdict::Applied,
        Ok(OperationResult::Denied { reason }) => Verdict::Denied(reason),
        Ok(OperationResult::Unsupported { reason }) => Verdict::Unsupported(reason),
        Ok(OperationResult::Partial { observed, detail }) => Verdict::Partial {
            observed: observed.is_some(),
            detail,
        },
        Ok(_) => Verdict::Other,
        Err(error) => Verdict::Failed(error),
    }
}

type Call = fn(&mut GnomeIpcClient, u64) -> Verdict;

const W: WindowId = WindowId::new(10);
const ID: OperationId = OperationId::FIRST;

/// One entry per state operation of the client.
const OPS: &[(&str, Call)] = &[
    ("focus", |c, e| {
        verdict(submitted(c, |t| submit_focus(t, e, ID, W)))
    }),
    ("activate_workspace", |c, e| {
        verdict(submitted(c, |t| {
            submit_activate_workspace(t, e, ID, WorkspaceId::new(2))
        }))
    }),
    ("move_to_workspace", |c, e| {
        verdict(submitted(c, |t| {
            submit_move_to_workspace(t, e, ID, W, WorkspaceId::new(2))
        }))
    }),
    ("sticky", |c, e| {
        verdict(submitted(c, |t| submit_sticky(t, e, ID, W, true)))
    }),
    ("maximize", |c, e| {
        verdict(submitted(c, |t| submit_maximize(t, e, ID, W, true)))
    }),
    ("unmaximize", |c, e| {
        verdict(submitted(c, |t| submit_maximize(t, e, ID, W, false)))
    }),
    ("minimize", |c, e| {
        verdict(submitted(c, |t| submit_minimize(t, e, ID, W)))
    }),
];

/// A connected client whose peer announces every state operation, reads the one command and
/// answers it with `reply` (`None`: stays silent with the socket open until told to stop).
fn peer(
    reply: Option<GnomeResponse>,
) -> (GnomeIpcClient, thread::JoinHandle<()>, mpsc::Sender<()>) {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
    let (done_tx, done_rx) = mpsc::channel::<()>();
    let server = thread::spawn(move || {
        ack_handshake(
            &mut server_sock,
            Some(&[
                BackendOperation::WindowFocusRequest,
                BackendOperation::WorkspaceActivate,
                BackendOperation::WindowWorkspaceMove,
                BackendOperation::WindowSticky,
                BackendOperation::WindowMaximize,
                BackendOperation::WindowUnmaximize,
                BackendOperation::WindowMinimize,
            ]),
        );
        read_frame(&mut server_sock).expect("the state command reaches the peer");
        if let Some(reply) = reply {
            write_frame(&mut server_sock, &serde_json::to_vec(&reply).unwrap()).unwrap();
        }
        let _ = done_rx.recv();
    });
    let mut client = GnomeIpcClient::new();
    client
        .connect(
            UnixTransport::new(client_sock),
            &MockPeerVerifier { reported_uid: 1000 },
            1000,
        )
        .expect("connect");
    (client, server, done_tx)
}

fn outcome(result: OperationReply) -> Option<GnomeResponse> {
    Some(GnomeResponse::OperationOutcome(result))
}

#[test]
fn every_state_operation_reports_a_refusal_as_failure_never_applied() {
    type Case = (&'static str, fn() -> Option<GnomeResponse>, Verdict);
    let replies: [Case; 4] = [
        (
            "denied",
            || {
                outcome(OperationReply::Denied {
                    operation_id: 1,
                    reason: "no".to_owned(),
                })
            },
            Verdict::Denied(DiagnosticCode::RequestFailed),
        ),
        (
            "refused frame",
            || {
                Some(GnomeResponse::Refused {
                    reason: "no".to_owned(),
                    protocol_version: None,
                })
            },
            Verdict::Denied(DiagnosticCode::RequestFailed),
        ),
        (
            "unsupported",
            || {
                outcome(OperationReply::Unsupported {
                    operation_id: 1,
                    reason: "no".to_owned(),
                })
            },
            Verdict::Unsupported(DiagnosticCode::CapabilityUnavailable),
        ),
        (
            "error",
            || {
                outcome(OperationReply::Error {
                    operation_id: 1,
                    message: "boom".to_owned(),
                })
            },
            Verdict::Failed(GnomeIpcError::Fault(IpcFault::Serialization(
                "boom".to_owned(),
            ))),
        ),
    ];
    for (op, call) in OPS {
        for (kind, reply, expected) in &replies {
            let (mut client, server, done) = peer(reply());
            let epoch = client.epoch();
            let got = call(&mut client, epoch);
            assert_ne!(got, Verdict::Applied, "{op}/{kind}");
            assert_eq!(&got, expected, "{op}/{kind}");
            done.send(()).unwrap();
            server.join().unwrap();
        }
    }
}

/// The extension's own refusal reasons (`extension.js`) are told apart; any other wording stays
/// `RequestFailed`. Both the outcome `denied` and the mid-session `refused` frame carry it.
#[test]
fn every_state_operation_tells_the_extensions_refusal_reasons_apart() {
    let known = [
        (REASON_EXTENSION_DISABLED, DiagnosticCode::ExtensionDisabled),
        (REASON_STALE_EPOCH, DiagnosticCode::StaleEpoch),
        (REASON_WINDOW_NOT_FOUND, DiagnosticCode::WindowNotFound),
        (
            REASON_WORKSPACE_NOT_FOUND,
            DiagnosticCode::WorkspaceNotFound,
        ),
        ("something new", DiagnosticCode::RequestFailed),
    ];
    for (op, call) in OPS {
        for (reason, code) in known {
            let frames = [
                outcome(OperationReply::Denied {
                    operation_id: 1,
                    reason: reason.to_owned(),
                }),
                Some(GnomeResponse::Refused {
                    reason: reason.to_owned(),
                    protocol_version: None,
                }),
            ];
            for frame in frames {
                let (mut client, server, done) = peer(frame);
                let epoch = client.epoch();
                let got = call(&mut client, epoch);
                assert_eq!(got, Verdict::Denied(code), "{op}/{reason}");
                assert!(code.is_denied(), "{code:?} is a proven refusal");
                done.send(()).unwrap();
                server.join().unwrap();
            }
        }
    }
}

/// Each operation waits for its command confirmation deadline, so they wait concurrently.
#[test]
fn every_state_operation_reports_a_timeout_as_failure_never_applied() {
    thread::scope(|scope| {
        for (op, call) in OPS {
            scope.spawn(move || {
                let (mut client, server, done) = peer(None);
                let epoch = client.epoch();
                let got = call(&mut client, epoch);
                assert_eq!(
                    got,
                    Verdict::Partial {
                        observed: false,
                        detail: DiagnosticCode::ConfirmationTimeout
                    },
                    "{op}"
                );
                assert!(!client.is_connected(), "{op}: the stream is dropped");
                done.send(()).unwrap();
                server.join().unwrap();
            });
        }
    });
}

/// `floating` and `fullscreen` are not wire operations, so the request is refused
/// as unsupported before it can reach the peer.
#[test]
fn floating_and_fullscreen_are_refused_as_unsupported_on_the_wire() {
    for action in ["fullscreen", "floating", "unfullscreen", "float"] {
        let command = serde_json::json!({"op": "set_window_state", "payload": {
            "epoch": 1, "operation_id": 1, "window_id": 10, "action": action}});
        assert!(
            serde_json::from_value::<GnomeCommand>(command).is_err(),
            "{action}"
        );
    }
}
