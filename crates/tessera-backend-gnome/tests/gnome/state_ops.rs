// SPDX-License-Identifier: GPL-3.0-or-later
//! Atomic state operations are applied only on the observed state.

use std::thread;
use tessera_backend_bridge::{
    submit_activate_workspace, submit_focus, submit_maximize, submit_minimize,
    submit_move_to_workspace, submit_sticky,
};
use tessera_backend_gnome::doubles::transport::submitted;

use tessera_backend::capabilities::BackendOperation;
use tessera_backend::facets::{FocusOutcome, RequestStatus};
use tessera_backend::operation::{DiagnosticCode, OperationId, OperationResult};
use tessera_core::WorkspaceId;
use tessera_core::layout::WindowId;

use crate::support::scripted_peer::ScriptedPeer;
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::doubles::peer::{receive, send};
use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::protocol::{
    GnomeCommand, GnomeResponse, Observation, OperationReply, WindowStateAction,
};

/// Handshake (acknowledging `announce`, or what the client offered), then, when `reply` is
/// `Some`, one command answered `applied` with that observation (`Some(None)`: with none).
/// Returns the client and the command the peer was handed (`None` if it never got one).
fn state_peer(
    announce: Option<Vec<String>>,
    reply: Option<Option<Observation>>,
    unchanged: bool,
) -> (GnomeIpcClient, thread::JoinHandle<Option<GnomeCommand>>) {
    ScriptedPeer::answering(|ack| {
        if let Some(announce) = announce {
            ack.supported_operations = announce;
        }
    })
    .connect(move |peer, _| {
        let observed = reply?;
        let command = receive(peer);
        let operation_id = match &command {
            GnomeCommand::FocusWindow { operation_id, .. }
            | GnomeCommand::ActivateWorkspace { operation_id, .. }
            | GnomeCommand::MoveWindowToWorkspace { operation_id, .. }
            | GnomeCommand::SetWindowState { operation_id, .. } => *operation_id,
            other => panic!("unexpected {other:?}"),
        };
        let outcome = GnomeResponse::OperationOutcome(match observed {
            Some(observed) => OperationReply::AppliedState {
                operation_id,
                observed,
                unchanged,
            },
            None => OperationReply::Applied {
                operation_id,
                observed_frame: None,
                signal_monotonic_us: None,
            },
        });
        send(peer, &outcome);
        Some(command)
    })
}

fn observe_with<T>(
    observed: Option<Observation>,
    call: impl FnOnce(&mut GnomeIpcClient, u64) -> Result<OperationResult<T>, GnomeIpcError>,
) -> (OperationResult<T>, GnomeCommand) {
    observe_with_unchanged(observed, false, call)
}

/// As [`observe_with`], the extension flagging whether the state already held before the request.
fn observe_with_unchanged<T>(
    observed: Option<Observation>,
    unchanged: bool,
    call: impl FnOnce(&mut GnomeIpcClient, u64) -> Result<OperationResult<T>, GnomeIpcError>,
) -> (OperationResult<T>, GnomeCommand) {
    let (mut client, server) = state_peer(None, Some(observed), unchanged);
    let epoch = client.epoch();
    let result = call(&mut client, epoch).expect("an outcome");
    (result, server.join().unwrap().expect("a command was sent"))
}

/// The value of an `Applied` result; any other result is `None`.
fn applied<T: Copy>(result: &OperationResult<T>) -> Option<T> {
    result
        .is_applied()
        .then(|| result.observed().copied())
        .flatten()
}

fn is_unconfirmed<T>(result: &OperationResult<T>) -> bool {
    matches!(
        result,
        OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::IncompleteObservation
        }
    )
}

#[test]
fn gnome_focus_is_applied_only_when_the_observed_focus_is_the_window() {
    let focus = |c: &mut GnomeIpcClient, e| {
        submitted(c, |t| submit_focus(t, e, OperationId(1), WindowId::new(7)))
    };
    let (result, sent) = observe_with(Some(Observation::Focus { window_id: Some(7) }), focus);
    assert!(result.is_applied(), "{result:?}");
    assert!(matches!(
        sent,
        GnomeCommand::FocusWindow { window_id: 7, .. }
    ));
    for wrong in [Some(8), None] {
        let (result, _) = observe_with(Some(Observation::Focus { window_id: wrong }), focus);
        assert!(is_unconfirmed(&result), "{wrong:?}: {result:?}");
    }
    assert!(is_unconfirmed(&observe_with(None, focus).0));
    let other = Some(Observation::Sticky {
        on_all_workspaces: true,
    });
    assert!(
        is_unconfirmed(&observe_with(other, focus).0),
        "another kind confirms nothing"
    );
}

#[test]
fn gnome_activate_workspace_is_applied_only_when_the_observed_workspace_is_the_target() {
    let activate = |c: &mut GnomeIpcClient, e| {
        submitted(c, |t| {
            submit_activate_workspace(t, e, OperationId(1), WorkspaceId::new(2))
        })
    };
    let (result, sent) = observe_with(Some(Observation::Workspace { workspace_id: 2 }), activate);
    assert!(result.is_applied(), "{result:?}");
    assert!(matches!(
        sent,
        GnomeCommand::ActivateWorkspace {
            workspace_id: 2,
            ..
        }
    ));
    let (result, _) = observe_with(Some(Observation::Workspace { workspace_id: 0 }), activate);
    assert!(is_unconfirmed(&result), "{result:?}");
    assert!(is_unconfirmed(&observe_with(None, activate).0));
}

#[test]
fn gnome_move_to_workspace_is_applied_only_when_the_window_lives_exactly_there() {
    let moved = |c: &mut GnomeIpcClient, e| {
        submitted(c, |t| {
            submit_move_to_workspace(t, e, OperationId(1), WindowId::new(7), WorkspaceId::new(2))
        })
    };
    let on = |ids: Vec<u32>| Some(Observation::WindowWorkspaces { workspace_ids: ids });
    let (result, sent) = observe_with(on(vec![2]), moved);
    assert!(result.is_applied(), "{result:?}");
    assert!(matches!(
        sent,
        GnomeCommand::MoveWindowToWorkspace {
            window_id: 7,
            workspace_id: 2,
            ..
        }
    ));
    for wrong in [vec![0], vec![0, 2], vec![]] {
        let (result, _) = observe_with(on(wrong.clone()), moved);
        assert!(is_unconfirmed(&result), "{wrong:?}: {result:?}");
    }
    assert!(is_unconfirmed(&observe_with(None, moved).0));
}

#[test]
fn gnome_sticky_is_applied_only_when_the_observed_state_is_the_requested_one() {
    for requested in [true, false] {
        let sticky = |c: &mut GnomeIpcClient, e| {
            submitted(c, |t| {
                submit_sticky(t, e, OperationId(1), WindowId::new(7), requested)
            })
        };
        let seen = |on_all_workspaces| Some(Observation::Sticky { on_all_workspaces });
        let (result, sent) = observe_with(seen(requested), sticky);
        assert!(result.is_applied(), "{requested}: {result:?}");
        let action = if requested {
            WindowStateAction::PinSticky
        } else {
            WindowStateAction::UnpinSticky
        };
        assert!(matches!(
            sent,
            GnomeCommand::SetWindowState { window_id: 7, action: a, .. } if a == action
        ));
        let (result, _) = observe_with(seen(!requested), sticky);
        assert!(is_unconfirmed(&result), "{requested}: {result:?}");
        assert!(is_unconfirmed(&observe_with(None, sticky).0));
    }
}

/// Maximize / unmaximize / minimize are applied only when the window state read back is the
/// requested one; an already satisfied request is a NoOp, never an Executed.
#[test]
fn gnome_window_state_is_applied_only_when_the_observed_state_is_the_requested_one() {
    let seen = |maximized, minimized| {
        Some(Observation::WindowState {
            maximized,
            minimized,
        })
    };
    let cases = [
        (
            "maximize",
            WindowStateAction::Maximize,
            (true, false),
            (false, false),
        ),
        (
            "unmaximize",
            WindowStateAction::Unmaximize,
            (false, false),
            (true, false),
        ),
        (
            "minimize",
            WindowStateAction::Minimize,
            (false, true),
            (false, false),
        ),
    ];
    for (name, action, good, bad) in cases {
        let call = |c: &mut GnomeIpcClient, e| match action {
            WindowStateAction::Maximize => submitted(c, |t| {
                submit_maximize(t, e, OperationId(1), WindowId::new(7), true)
            }),
            WindowStateAction::Unmaximize => submitted(c, |t| {
                submit_maximize(t, e, OperationId(1), WindowId::new(7), false)
            }),
            _ => submitted(c, |t| {
                submit_minimize(t, e, OperationId(1), WindowId::new(7))
            }),
        };
        let (result, sent) = observe_with(seen(good.0, good.1), call);
        assert_eq!(
            applied(&result).map(|outcome| (outcome.window, outcome.status)),
            Some((WindowId::new(7), RequestStatus::Executed)),
            "{name}: {result:?}"
        );
        assert!(
            matches!(sent, GnomeCommand::SetWindowState { window_id: 7, action: a, .. } if a == action),
            "{name}: {sent:?}"
        );
        let (result, _) = observe_with(seen(bad.0, bad.1), call);
        assert!(is_unconfirmed(&result), "{name}: {result:?}");
        assert!(is_unconfirmed(&observe_with(None, call).0), "{name}");
        let other = Some(Observation::Sticky {
            on_all_workspaces: true,
        });
        assert!(is_unconfirmed(&observe_with(other, call).0), "{name}");
        let (result, _) = observe_with_unchanged(seen(good.0, good.1), true, call);
        assert_eq!(
            applied(&result).map(|outcome| outcome.status),
            Some(RequestStatus::NoOp),
            "{name}: the state already held"
        );
    }
}

/// Focusing the window that already holds the focus is a NoOp, as on X11.
#[test]
fn gnome_focus_of_the_focused_window_is_a_noop() {
    let focus = |c: &mut GnomeIpcClient, e| {
        submitted(c, |t| submit_focus(t, e, OperationId(1), WindowId::new(7)))
    };
    let focused = || Some(Observation::Focus { window_id: Some(7) });
    let (result, _) = observe_with_unchanged(focused(), true, focus);
    assert_eq!(
        applied(&result),
        Some(FocusOutcome::NoOp {
            window: WindowId::new(7)
        }),
        "{result:?}"
    );
    let (result, _) = observe_with_unchanged(focused(), false, focus);
    assert_eq!(
        applied(&result),
        Some(FocusOutcome::Executed {
            window: WindowId::new(7)
        })
    );
}

/// An operation the extension did not announce is Unsupported and never sent.
#[test]
fn gnome_unannounced_state_operations_are_unsupported_and_never_sent() {
    fn unsupported<T>(result: Result<OperationResult<T>, GnomeIpcError>) -> bool {
        matches!(
            result,
            Ok(OperationResult::Unsupported {
                reason: DiagnosticCode::CapabilityUnavailable
            })
        )
    }
    let (mut client, server) = state_peer(Some(vec!["window_enumerate".into()]), None, false);
    let epoch = client.epoch();
    assert!(unsupported(submitted(&mut client, |t| submit_focus(
        t,
        epoch,
        OperationId(1),
        WindowId::new(7)
    ))));
    assert!(unsupported(submitted(&mut client, |t| {
        submit_activate_workspace(t, epoch, OperationId(2), WorkspaceId::new(2))
    })));
    assert!(unsupported(submitted(&mut client, |t| {
        submit_move_to_workspace(
            t,
            epoch,
            OperationId(3),
            WindowId::new(7),
            WorkspaceId::new(2),
        )
    })));
    assert!(unsupported(submitted(&mut client, |t| submit_sticky(
        t,
        epoch,
        OperationId(4),
        WindowId::new(7),
        true
    ))));
    assert!(unsupported(submitted(&mut client, |t| submit_maximize(
        t,
        epoch,
        OperationId(5),
        WindowId::new(7),
        true
    ))));
    assert!(unsupported(submitted(&mut client, |t| submit_maximize(
        t,
        epoch,
        OperationId(6),
        WindowId::new(7),
        false
    ))));
    assert!(unsupported(submitted(&mut client, |t| submit_minimize(
        t,
        epoch,
        OperationId(7),
        WindowId::new(7)
    ))));
    assert_eq!(server.join().unwrap(), None);
}

/// The state operations the client offers in the handshake are announced once the extension
/// acknowledges them.
#[test]
fn gnome_acknowledged_state_operations_are_announced() {
    let (client, server) = state_peer(None, None, false);
    let announced = client.announced_operations();
    for op in [
        BackendOperation::WindowFocusRequest,
        BackendOperation::WorkspaceActivate,
        BackendOperation::WindowWorkspaceMove,
        BackendOperation::WindowSticky,
        BackendOperation::WindowMaximize,
        BackendOperation::WindowUnmaximize,
        BackendOperation::WindowMinimize,
    ] {
        assert!(announced.contains(op), "{op:?} is not announced");
    }
    server.join().unwrap();
}

#[test]
fn an_applied_reply_with_an_observed_state_decodes_to_applied_state() {
    let state: OperationReply = serde_json::from_str(
        r#"{"status":"applied","detail":{"operation_id":3,"observed_state":{"kind":"workspace","workspace_id":2},"unchanged":true}}"#,
    )
    .expect("a decodable reply");
    assert_eq!(
        state,
        OperationReply::AppliedState {
            operation_id: 3,
            observed: Observation::Workspace { workspace_id: 2 },
            unchanged: true,
        }
    );
    let unflagged: OperationReply = serde_json::from_str(
        r#"{"status":"applied","detail":{"operation_id":3,"observed_state":{"kind":"workspace","workspace_id":2}}}"#,
    )
    .expect("a decodable reply");
    assert!(matches!(
        unflagged,
        OperationReply::AppliedState {
            unchanged: false,
            ..
        }
    ));
}
