// SPDX-License-Identifier: GPL-3.0-or-later
//! Operation outcome decoding: applied, refused and unconfirmed contracts.

use crate::fake_script::{Daemon, QUICK, answer, on_bus, page, rect, serve_on_bus, window};
use crate::{admitting_adapter, applied, outcome, resync};
use std::sync::Mutex;
use tessera_backend::IpcFault;
use tessera_backend::facets::{
    FocusOutcome, GeometryOutcome, GeometryStatus, RequestStatus, WindowStickyOutcome,
    WindowWorkspaceMoveOutcome, WorkspaceActivationOutcome,
};
use tessera_backend::operation::{DiagnosticCode, OperationId, OperationResult};
use tessera_backend::registry::BackendEvent;
use tessera_backend::registry::BackendFactory;
use tessera_backend_bridge::WireRect;
use tessera_backend_bridge::{
    submit_activate_workspace, submit_and_observe_geometry, submit_decoration, submit_focus,
    submit_maximize, submit_minimize, submit_move_to_workspace, submit_sticky,
};
use tessera_backend_kwin::KWinIpcClient;
use tessera_backend_kwin::error::KWinIpcError;
use tessera_backend_kwin::fake_script::transport;
use tessera_backend_kwin::protocol::{
    DENIED_FULLSCREEN, DENIED_UNKNOWN_WINDOW, DENIED_UNKNOWN_WORKSPACE, DENIED_WINDOW_FIXED,
    KWinCommand, KWinEvent, KWinPush, KWinReply, KWinResponse, Observation, OperationReply,
    WindowStateAction,
};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_accepted_move_resize_reports_the_frame_the_script_observed() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    let target = rect(100, 100, 800, 600);

    let script_thread = answer(&script, epoch, 1, move |command| match command {
        KWinCommand::MoveResizeWindow {
            operation_id,
            frame,
            ..
        } => outcome(OperationReply::Applied {
            operation_id: *operation_id,
            observed_frame: Some(*frame),
            signal_monotonic_us: None,
        }),
        other => panic!("unexpected {other:?}"),
    });
    let result = submit_and_observe_geometry(
        &mut transport(&daemon.client),
        epoch,
        OperationId(41),
        WindowId::new(7),
        target,
    )
    .expect("the script answers");
    let OperationResult::Applied { observed, .. } = result else {
        panic!("expected Applied, got {result:?}");
    };
    assert_eq!(
        observed.with_times(None, None),
        GeometryOutcome::new(WindowId::new(7), target, target, GeometryStatus::Applied)
    );
    assert_eq!(
        script_thread.join().expect("the script thread ends"),
        [KWinCommand::MoveResizeWindow {
            epoch,
            operation_id: 41,
            window_id: 7,
            frame: WireRect::new(100, 100, 800, 600),
        }]
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_resize_pending_is_not_classified_as_clamped() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    let script_thread = answer(&script, epoch, 1, move |command| match command {
        KWinCommand::MoveResizeWindow { operation_id, .. } => outcome(OperationReply::Applied {
            operation_id: *operation_id,
            observed_frame: None,
            signal_monotonic_us: None,
        }),
        other => panic!("unexpected {other:?}"),
    });
    let result = submit_and_observe_geometry(
        &mut transport(&daemon.client),
        epoch,
        OperationId(41),
        WindowId::new(7),
        rect(100, 100, 800, 600),
    )
    .expect("the script answers");
    // The script answered before the client acked the resize: no frame to judge yet.
    assert!(
        matches!(
            result,
            OperationResult::PendingConfirmation {
                operation_id: OperationId(41),
                ..
            }
        ),
        "{result:?}"
    );
    script_thread.join().expect("the script thread ends");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_operation_is_never_reported_applied() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);

    // One scripted answer per request, in order; the last answers another request's id.
    let mut answers = vec![
        outcome(OperationReply::Denied {
            operation_id: 1,
            reason: DENIED_WINDOW_FIXED.to_owned(),
        }),
        outcome(OperationReply::Unsupported {
            operation_id: 2,
            reason: "no such operation".to_owned(),
        }),
        KWinResponse::Refused {
            reason: "unknown window".to_owned(),
        },
        outcome(OperationReply::Error {
            operation_id: 4,
            message: "kwin threw".to_owned(),
        }),
        outcome(OperationReply::Applied {
            operation_id: 99,
            observed_frame: None,
            signal_monotonic_us: None,
        }),
    ]
    .into_iter();
    let script_thread = answer(&script, epoch, 5, move |_| {
        answers.next().expect("one answer per round")
    });

    let submit = |id: u64| {
        submit_and_observe_geometry(
            &mut transport(&daemon.client),
            epoch,
            OperationId(id),
            WindowId::new(7),
            rect(0, 0, 800, 600),
        )
    };
    assert_eq!(
        submit(1),
        Ok(OperationResult::Denied {
            reason: DiagnosticCode::WindowFixed
        })
    );
    assert_eq!(
        submit(2),
        Ok(OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable
        })
    );
    assert_eq!(
        submit(3),
        Ok(OperationResult::Denied {
            reason: DiagnosticCode::RequestFailed
        })
    );
    assert_eq!(
        submit(4),
        Err(KWinIpcError::Fault(IpcFault::Serialization(
            "kwin threw".to_owned()
        )))
    );
    assert_eq!(
        submit(5),
        Err(KWinIpcError::Fault(IpcFault::Serialization(
            "outcome for operation 99, expected 5".to_owned()
        )))
    );
    script_thread.join().expect("the script thread ends");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_the_compositor_forbids_to_move_is_denied_with_its_own_code() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    let mut answers = vec![(1, DENIED_FULLSCREEN)].into_iter();
    let script_thread = answer(&script, epoch, 1, move |_| {
        let (operation_id, reason) = answers.next().expect("one answer per round");
        outcome(OperationReply::Denied {
            operation_id,
            reason: reason.to_owned(),
        })
    });
    let submit = |id: u64| {
        submit_and_observe_geometry(
            &mut transport(&daemon.client),
            epoch,
            OperationId(id),
            WindowId::new(7),
            rect(0, 0, 800, 600),
        )
    };
    assert_eq!(
        submit(1),
        Ok(OperationResult::Denied {
            reason: DiagnosticCode::WindowFullscreen
        })
    );
    script_thread.join().expect("the script thread ends");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn unknown_window_and_workspace_denials_keep_their_own_codes() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    let mut answers = vec![
        (1, DENIED_UNKNOWN_WINDOW),
        (2, DENIED_UNKNOWN_WORKSPACE),
        (3, "no"),
    ]
    .into_iter();
    let script_thread = answer(&script, epoch, 3, move |_| {
        let (operation_id, reason) = answers.next().expect("one answer per round");
        outcome(OperationReply::Denied {
            operation_id,
            reason: reason.to_owned(),
        })
    });
    let submit = |id: u64| {
        submit_and_observe_geometry(
            &mut transport(&daemon.client),
            epoch,
            OperationId(id),
            WindowId::new(7),
            rect(0, 0, 800, 600),
        )
    };
    let denied = |reason| Ok(OperationResult::Denied { reason });
    assert_eq!(submit(1), denied(DiagnosticCode::WindowNotFound));
    assert_eq!(submit(2), denied(DiagnosticCode::WorkspaceNotFound));
    assert_eq!(submit(3), denied(DiagnosticCode::RequestFailed));
    script_thread.join().expect("the script thread ends");
}

/// The observed frame, not the script's word, decides `Applied`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_applied_with_a_different_observed_frame_is_not_confirmed() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    let target = rect(100, 100, 800, 600);
    let observed = rect(110, 120, 700, 500);
    let script_thread = answer(&script, epoch, 1, move |command| match command {
        KWinCommand::MoveResizeWindow { operation_id, .. } => outcome(OperationReply::Applied {
            operation_id: *operation_id,
            observed_frame: Some(WireRect::new(110, 120, 700, 500)),
            signal_monotonic_us: None,
        }),
        other => panic!("unexpected {other:?}"),
    });
    let result = submit_and_observe_geometry(
        &mut transport(&daemon.client),
        epoch,
        OperationId(41),
        WindowId::new(7),
        target,
    )
    .expect("the script answers");
    assert_eq!(
        untimed(result),
        OperationResult::Partial {
            observed: Some(GeometryOutcome::new(
                WindowId::new(7),
                target,
                observed,
                GeometryStatus::Clamped
            )),
            detail: DiagnosticCode::IncompleteObservation,
        }
    );
    script_thread.join().expect("the script thread ends");
}

/// The driver stamps the signal and re-read instants; the contract compares the frame, not the clock.
fn untimed(result: OperationResult<GeometryOutcome>) -> OperationResult<GeometryOutcome> {
    match result {
        OperationResult::Partial {
            observed: Some(outcome),
            detail,
        } => OperationResult::Partial {
            observed: Some(outcome.with_times(None, None)),
            detail,
        },
        other => other,
    }
}

fn rejected(window: u64, requested: Rect, effective: Rect) -> OperationResult<GeometryOutcome> {
    OperationResult::Partial {
        observed: Some(GeometryOutcome::new(
            WindowId::new(window),
            requested,
            effective,
            GeometryStatus::Rejected,
        )),
        detail: DiagnosticCode::IncompleteObservation,
    }
}

/// A reread equal to the snapshot frame means the move changed nothing.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_reread_equal_to_the_snapshot_frame_is_rejected() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let script_thread = answer(&script, epoch, 2, move |command| match command {
        KWinCommand::RequestSnapshotPage { .. } => {
            KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
        }
        KWinCommand::MoveResizeWindow { operation_id, .. } => outcome(OperationReply::Applied {
            operation_id: *operation_id,
            observed_frame: Some(WireRect::new(10, 20, 640, 480)),
            signal_monotonic_us: None,
        }),
        other => panic!("unexpected {other:?}"),
    });
    daemon.client.fetch_snapshot().expect("snapshot");
    let target = rect(100, 100, 800, 600);
    let result = submit_and_observe_geometry(
        &mut transport(&daemon.client),
        epoch,
        OperationId(41),
        WindowId::new(7),
        target,
    )
    .expect("the script answers");
    assert_eq!(untimed(result), rejected(7, target, rect(10, 20, 640, 480)));
    script_thread.join().expect("the script thread ends");
}

/// The cache follows `WindowFrameChanged`, so a reread equal to the last pushed frame is rejected.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_reread_equal_to_the_last_pushed_frame_is_rejected() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    let pushed = KWinEvent::WindowFrameChanged {
        seq: 1,
        epoch,
        window_id: 7,
        window_type: tessera_backend_bridge::WireWindowType::Normal,
        frame: Some(WireRect::new(110, 120, 700, 500)),
    };
    assert_eq!(script.push(&KWinPush::Event(pushed)), KWinReply::Accepted);
    let script_thread = answer(&script, epoch, 1, move |command| match command {
        KWinCommand::MoveResizeWindow { operation_id, .. } => outcome(OperationReply::Applied {
            operation_id: *operation_id,
            observed_frame: Some(WireRect::new(110, 120, 700, 500)),
            signal_monotonic_us: None,
        }),
        other => panic!("unexpected {other:?}"),
    });
    let target = rect(100, 100, 800, 600);
    let result = submit_and_observe_geometry(
        &mut transport(&daemon.client),
        epoch,
        OperationId(42),
        WindowId::new(7),
        target,
    )
    .expect("the script answers");
    assert_eq!(
        untimed(result),
        rejected(7, target, rect(110, 120, 700, 500))
    );
    script_thread.join().expect("the script thread ends");
}

/// Runs one operation against a scripted peer that answers with `observed` (or with no
/// observation); returns the daemon's verdict and the command the script was handed.
fn observe_with<T>(
    observed: Option<Observation>,
    call: impl FnOnce(&std::sync::Arc<KWinIpcClient>, u64) -> Result<OperationResult<T>, KWinIpcError>,
) -> (OperationResult<T>, KWinCommand) {
    observe_with_unchanged(observed, false, call)
}

/// As [`observe_with`], the script flagging whether the state already held before the request.
fn observe_with_unchanged<T>(
    observed: Option<Observation>,
    unchanged: bool,
    call: impl FnOnce(&std::sync::Arc<KWinIpcClient>, u64) -> Result<OperationResult<T>, KWinIpcError>,
) -> (OperationResult<T>, KWinCommand) {
    let daemon = Daemon::start(QUICK).expect("the caller checked on_bus()");
    let script = crate::fake_script::connect_script();
    let epoch = script.hello_announcing(&[
        "focus_window",
        "activate_workspace",
        "move_window_to_workspace",
        "set_window_state",
    ]);
    resync(&daemon.client, &script, epoch);
    let thread = answer(&script, epoch, 1, move |command| {
        let operation_id = match command {
            KWinCommand::FocusWindow { operation_id, .. }
            | KWinCommand::ActivateWorkspace { operation_id, .. }
            | KWinCommand::MoveWindowToWorkspace { operation_id, .. }
            | KWinCommand::SetWindowState { operation_id, .. } => *operation_id,
            other => panic!("unexpected {other:?}"),
        };
        outcome(match observed.clone() {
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
        })
    });
    let result = call(&daemon.client, epoch).expect("the script answers");
    let sent = thread.join().expect("the script thread ends").remove(0);
    (result, sent)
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
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_focus_is_applied_only_when_the_observed_focus_is_the_window() {
    if !on_bus() {
        return;
    }
    let focus = |client: &std::sync::Arc<KWinIpcClient>, epoch| {
        submit_focus(
            &mut transport(client),
            epoch,
            OperationId(1),
            WindowId::new(7),
        )
    };
    let (result, sent) = observe_with(Some(Observation::Focus { window_id: Some(7) }), focus);
    assert!(result.is_applied(), "{result:?}");
    assert!(matches!(
        sent,
        KWinCommand::FocusWindow { window_id: 7, .. }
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
        "another kind of observation confirms nothing"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_activate_workspace_is_applied_only_when_the_observed_workspace_is_the_target() {
    if !on_bus() {
        return;
    }
    let activate = |client: &std::sync::Arc<KWinIpcClient>, epoch| {
        submit_activate_workspace(
            &mut transport(client),
            epoch,
            OperationId(1),
            WorkspaceId::new(2),
        )
    };
    // App workspace 2 is the script's desktop 3.
    let (result, sent) = observe_with(Some(Observation::Workspace { workspace_id: 3 }), activate);
    assert!(result.is_applied(), "{result:?}");
    assert!(matches!(
        sent,
        KWinCommand::ActivateWorkspace {
            workspace_id: 3,
            ..
        }
    ));
    for wrong in [2, 0, 4] {
        let (result, _) = observe_with(
            Some(Observation::Workspace {
                workspace_id: wrong,
            }),
            activate,
        );
        assert!(is_unconfirmed(&result), "{wrong}: {result:?}");
    }
    assert!(is_unconfirmed(&observe_with(None, activate).0));
    let (result, _) = observe_with_unchanged(
        Some(Observation::Workspace { workspace_id: 3 }),
        true,
        activate,
    );
    assert!(matches!(
        applied(&result),
        Some(WorkspaceActivationOutcome::NoOp { workspace }) if workspace == WorkspaceId::new(2)
    ));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_move_to_workspace_is_applied_only_when_the_window_lives_exactly_there() {
    if !on_bus() {
        return;
    }
    let moved = |client: &std::sync::Arc<KWinIpcClient>, epoch| {
        submit_move_to_workspace(
            &mut transport(client),
            epoch,
            OperationId(1),
            WindowId::new(7),
            WorkspaceId::new(2),
        )
    };
    let on = |ids: Vec<u32>| Some(Observation::WindowWorkspaces { workspace_ids: ids });
    let (result, sent) = observe_with(on(vec![3]), moved);
    assert!(result.is_applied(), "{result:?}");
    assert!(matches!(
        sent,
        KWinCommand::MoveWindowToWorkspace {
            window_id: 7,
            workspace_id: 3,
            ..
        }
    ));
    for wrong in [vec![2], vec![2, 3], vec![], vec![0]] {
        let (result, _) = observe_with(on(wrong.clone()), moved);
        assert!(is_unconfirmed(&result), "{wrong:?}: {result:?}");
    }
    let (result, _) = observe_with_unchanged(on(vec![3]), true, moved);
    assert!(matches!(
        applied(&result),
        Some(WindowWorkspaceMoveOutcome::NoOp { workspace, .. }) if workspace == WorkspaceId::new(2)
    ));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_sticky_is_applied_only_when_the_observed_state_is_the_requested_one() {
    if !on_bus() {
        return;
    }
    for requested in [true, false] {
        let sticky = |client: &std::sync::Arc<KWinIpcClient>, epoch| {
            submit_sticky(
                &mut transport(client),
                epoch,
                OperationId(1),
                WindowId::new(7),
                requested,
            )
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
            KWinCommand::SetWindowState { window_id: 7, action: a, .. } if a == action
        ));
        let (result, _) = observe_with(seen(!requested), sticky);
        assert!(is_unconfirmed(&result), "{requested}: {result:?}");
        let (result, _) = observe_with_unchanged(seen(requested), true, sticky);
        assert_eq!(
            applied(&result),
            Some(WindowStickyOutcome::NoOp {
                window: WindowId::new(7),
                sticky: requested,
            }),
            "{requested}: the state already held"
        );
    }
}

/// Maximize / unmaximize / minimize are applied only when the window state read back is the
/// requested one; an already satisfied request is a NoOp, never an Executed.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_window_state_is_applied_only_when_the_observed_state_is_the_requested_one() {
    if !on_bus() {
        return;
    }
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
        let call = |client: &std::sync::Arc<KWinIpcClient>, epoch| match action {
            WindowStateAction::Maximize => submit_maximize(
                &mut transport(client),
                epoch,
                OperationId(1),
                WindowId::new(7),
                true,
            ),
            WindowStateAction::Unmaximize => submit_maximize(
                &mut transport(client),
                epoch,
                OperationId(1),
                WindowId::new(7),
                false,
            ),
            _ => submit_minimize(
                &mut transport(client),
                epoch,
                OperationId(1),
                WindowId::new(7),
            ),
        };
        let (result, sent) = observe_with(seen(good.0, good.1), call);
        assert_eq!(
            applied(&result).map(|outcome| (outcome.window, outcome.status)),
            Some((WindowId::new(7), RequestStatus::Executed)),
            "{name}: {result:?}"
        );
        assert!(
            matches!(sent, KWinCommand::SetWindowState { window_id: 7, action: a, .. } if a == action),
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
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_focus_of_the_focused_window_is_a_noop() {
    if !on_bus() {
        return;
    }
    let focus = |client: &std::sync::Arc<KWinIpcClient>, epoch| {
        submit_focus(
            &mut transport(client),
            epoch,
            OperationId(1),
            WindowId::new(7),
        )
    };
    let (result, _) =
        observe_with_unchanged(Some(Observation::Focus { window_id: Some(7) }), true, focus);
    assert_eq!(
        applied(&result),
        Some(FocusOutcome::NoOp {
            window: WindowId::new(7)
        }),
        "{result:?}"
    );
    let (result, _) = observe_with_unchanged(
        Some(Observation::Focus { window_id: Some(7) }),
        false,
        focus,
    );
    assert_eq!(
        applied(&result),
        Some(FocusOutcome::Executed {
            window: WindowId::new(7)
        })
    );
}

/// The desktops of the fake script: it resolves `desktops[id - 1]` as the real one does.
const DESKTOPS: u32 = 3;

fn desktop_index(wire: u32) -> Option<u32> {
    wire.checked_sub(1).filter(|index| *index < DESKTOPS)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn activating_or_moving_to_workspace_k_reaches_desktop_k() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.hello_announcing(&[
        "request_snapshot_page",
        "activate_workspace",
        "move_window_to_workspace",
    ]);
    resync(&daemon.client, &script, epoch);

    // The desktop (0-based index) the script reached with its last command.
    let reached = std::sync::Arc::new(Mutex::new(None::<u32>));
    let seen = std::sync::Arc::clone(&reached);
    let rounds = 2 * (DESKTOPS as usize + 1);
    let thread = answer(&script, epoch, rounds, move |command| {
        let (operation_id, wire, activating) = match command {
            KWinCommand::ActivateWorkspace {
                operation_id,
                workspace_id,
                ..
            } => (*operation_id, *workspace_id, true),
            KWinCommand::MoveWindowToWorkspace {
                operation_id,
                workspace_id,
                ..
            } => (*operation_id, *workspace_id, false),
            other => panic!("unexpected {other:?}"),
        };
        let Some(index) = desktop_index(wire) else {
            return outcome(OperationReply::Denied {
                operation_id,
                reason: "unknown workspace".to_owned(),
            });
        };
        *seen.lock().unwrap() = Some(index);
        let number = index + 1; // read back 1-based, as the script does
        outcome(OperationReply::AppliedState {
            operation_id,
            observed: if activating {
                Observation::Workspace {
                    workspace_id: number,
                }
            } else {
                Observation::WindowWorkspaces {
                    workspace_ids: vec![number],
                }
            },
            unchanged: false,
        })
    });
    let client = &daemon.client;
    for k in 0..=DESKTOPS {
        let workspace = WorkspaceId::new(k);
        *reached.lock().unwrap() = None;
        let activated = submit_activate_workspace(
            &mut transport(client),
            epoch,
            OperationId(10 + u64::from(k)),
            workspace,
        )
        .expect("the script answers");
        let activated_to = reached.lock().unwrap().take();
        let moved = submit_move_to_workspace(
            &mut transport(client),
            epoch,
            OperationId(20 + u64::from(k)),
            WindowId::new(7),
            workspace,
        )
        .expect("the script answers");
        let moved_to = reached.lock().unwrap().take();
        if k < DESKTOPS {
            assert_eq!(
                activated_to,
                Some(k),
                "activate {k} reached another desktop"
            );
            assert_eq!(moved_to, Some(k), "move to {k} reached another desktop");
            assert_eq!(applied(&activated).map(|o| o.workspace()), Some(workspace));
            assert_eq!(applied(&moved).map(|o| o.workspace()), Some(workspace));
        } else {
            assert!(
                matches!(activated, OperationResult::Denied { .. }),
                "{activated:?}"
            );
            assert!(matches!(moved, OperationResult::Denied { .. }), "{moved:?}");
        }
    }
    thread.join().expect("the script thread ends");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_workspace_changed_event_decodes_to_the_zero_based_workspace() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let sent = |seq, workspace_id| {
        let event = KWinEvent::WorkspaceChanged {
            seq,
            epoch,
            workspace_id,
        };
        assert_eq!(script.push(&KWinPush::Event(event)), KWinReply::Accepted);
    };
    sent(1, 3);
    sent(2, 0); // desktop 0 does not exist: nothing to report
    let driver = adapter.open_inspection().expect("the inspection session");
    let events = driver.events().expect("events drain");
    assert!(
        matches!(events.as_slice(), [BackendEvent::WorkspaceChanged(w)] if *w == WorkspaceId::new(2)),
        "{events:?}"
    );
}

/// The script's answer to a decoration command: the border state it read back.
fn border_read_back(
    command: &KWinCommand,
    hidden: bool,
    ours: bool,
    unchanged: bool,
) -> KWinResponse {
    let KWinCommand::SetWindowDecoration { operation_id, .. } = command else {
        panic!("unexpected {command:?}");
    };
    outcome(OperationReply::AppliedState {
        operation_id: *operation_id,
        observed: Observation::Decoration { hidden, ours },
        unchanged,
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_hide_is_applied_only_when_the_script_reads_the_border_gone() {
    use tessera_backend::facets::{DecorationOutcome, Decorations};
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    let window = WindowId::new(7);
    // Border gone and changed by the request; the same again, already bare; a client that kept
    // its border (it draws its own).
    let mut reads = vec![
        (true, true, false),
        (true, true, true),
        (false, false, false),
    ]
    .into_iter();
    let script_thread = answer(&script, epoch, 3, move |command| {
        let (hidden, ours, unchanged) = reads.next().expect("one answer per round");
        border_read_back(command, hidden, ours, unchanged)
    });
    let submit = |id: u64| {
        submit_decoration(
            &mut transport(&daemon.client),
            epoch,
            OperationId(id),
            window,
            Decorations::Hidden,
        )
    };
    let outcome = |executed| {
        let decorations = Decorations::Hidden;
        if executed {
            DecorationOutcome::Executed {
                window,
                decorations,
            }
        } else {
            DecorationOutcome::NoOp {
                window,
                decorations,
            }
        }
    };
    assert_eq!(applied(&submit(1).expect("answered")), Some(outcome(true)));
    assert_eq!(applied(&submit(2).expect("answered")), Some(outcome(false)));
    assert_eq!(
        submit(3),
        Ok(OperationResult::Denied {
            reason: DiagnosticCode::ClientSideDecoratedRefused
        })
    );
    let seen = script_thread.join().expect("the script thread ends");
    assert!(
        seen.iter().all(|command| matches!(
            command,
            KWinCommand::SetWindowDecoration {
                window_id: 7,
                hidden: true,
                ..
            }
        )),
        "{seen:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_restore_is_applied_only_when_no_border_tessera_removed_is_left() {
    use tessera_backend::facets::{DecorationOutcome, Decorations};
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    let window = WindowId::new(7);
    // Border back; the border Tessera removed is still gone; a window that was bare before
    // (not Tessera's), which a restore leaves as it is.
    let mut reads = vec![
        (false, false, false),
        (true, true, false),
        (true, false, true),
    ]
    .into_iter();
    let script_thread = answer(&script, epoch, 3, move |command| {
        let (hidden, ours, unchanged) = reads.next().expect("one answer per round");
        border_read_back(command, hidden, ours, unchanged)
    });
    let submit = |id: u64| {
        submit_decoration(
            &mut transport(&daemon.client),
            epoch,
            OperationId(id),
            window,
            Decorations::Restored,
        )
    };
    let outcome = |executed| {
        let decorations = Decorations::Restored;
        if executed {
            DecorationOutcome::Executed {
                window,
                decorations,
            }
        } else {
            DecorationOutcome::NoOp {
                window,
                decorations,
            }
        }
    };
    assert_eq!(applied(&submit(1).expect("answered")), Some(outcome(true)));
    assert_eq!(submit(2), Ok(OperationResult::unconfirmed()));
    assert_eq!(applied(&submit(3).expect("answered")), Some(outcome(false)));
    script_thread.join().expect("the script thread ends");
}

/// What the application sees: a refusal travels as the typed error the policy keys on, never as
/// a success that left the window unchanged.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_decoration_facet_turns_a_refused_border_into_a_typed_refusal() {
    use tessera_backend::facets::{DecorationRefusal, Decorations};
    use tessera_backend::registry::{BackendError, SessionDriver};
    use tessera_backend_kwin::KWinSessionDriver;
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    let window = WindowId::new(7);
    let driver = KWinSessionDriver::new(std::sync::Arc::clone(&daemon.client));
    let facet = driver
        .decorations()
        .expect("the script announced the command");
    let mut answers = vec![(false, false), (true, true), (true, true)].into_iter();
    let script_thread = answer(&script, epoch, 5, move |command| {
        let KWinCommand::SetWindowDecoration { operation_id, .. } = command else {
            panic!("unexpected {command:?}");
        };
        match answers.next() {
            Some((hidden, ours)) => border_read_back(command, hidden, ours, false),
            // The fourth and fifth: the window went full screen, which KWin does not change.
            None => outcome(OperationReply::Denied {
                operation_id: *operation_id,
                reason: DENIED_FULLSCREEN.to_owned(),
            }),
        }
    });
    // The client kept its border.
    assert!(matches!(
        facet.set_decorations(window, Decorations::Hidden),
        Err(BackendError::DecorationsRefused {
            reason: DecorationRefusal::ClientSide,
            ..
        })
    ));
    // A hidden window whose border the restore did not bring back is asked again.
    assert!(matches!(
        facet.set_decorations(window, Decorations::Restored),
        Ok(OperationResult::Partial { observed: None, .. })
    ));
    // The border is gone, read back.
    assert!(
        facet
            .set_decorations(window, Decorations::Hidden)
            .expect("answered")
            .is_applied()
    );
    // Full screen: a hide is refused for good until it leaves full screen, a restore stays open.
    assert!(matches!(
        facet.set_decorations(window, Decorations::Hidden),
        Err(BackendError::DecorationsRefused {
            reason: DecorationRefusal::Fullscreen,
            ..
        })
    ));
    assert!(matches!(
        facet.set_decorations(window, Decorations::Restored),
        Ok(OperationResult::Partial { observed: None, .. })
    ));
    script_thread.join().expect("the script thread ends");
}
