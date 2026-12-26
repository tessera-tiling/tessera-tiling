// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::Unanswered;
use tessera_backend::facets::{
    DecorationFacet, DecorationRefusal, Decorations, GeometryRequest, GeometryStatus,
    MinimumClientSize, WindowFocusRequest, WindowFullscreen, WindowMaximize, WindowMinimize,
    WindowSticky, WindowWorkspaceMove, WorkspaceActivation,
};
use tessera_backend::operation::DiagnosticCode;
use tessera_backend::{
    BackendError, OperationResult, SessionDriver, Snapshot, WindowId, WindowInfo, WindowMetadata,
};
use tessera_backend_bridge::{BridgeCommand, BridgeSignal, Observation, OperationReply, WireRect};
use tessera_backend_test_support::{assert_eq, ordinary};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_core::observed::{Observed, WindowMembership};

use super::driver::{Shared, open};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).unwrap()
}

fn applied_frame(frame: Option<Rect>) -> Result<OperationReply, Unanswered> {
    Ok(OperationReply::Applied {
        operation_id: 0,
        observed_frame: frame.map(WireRect::from_rect),
        signal_monotonic_us: None,
    })
}

fn applied_state(observed: Observation) -> Result<OperationReply, Unanswered> {
    Ok(OperationReply::AppliedState {
        operation_id: 0,
        observed,
        unchanged: false,
    })
}

fn script(peer: &Shared, replies: impl IntoIterator<Item = Result<OperationReply, Unanswered>>) {
    peer.lock().unwrap().replies.extend(replies);
}

const WINDOW: WindowId = WindowId::new(10);

/// A snapshot holding [`WINDOW`] at `frame`, its client 10 px narrower and 20 px shorter.
fn snapshot_with(frame: Rect, fullscreen: bool, fixed_size: bool) -> Snapshot {
    let client = rect(
        frame.x(),
        frame.y(),
        frame.width() - 10,
        frame.height() - 20,
    );
    let mut state = ordinary();
    state.fullscreen = Observed::Known(fullscreen);
    state.fixed_size = Observed::Known(fixed_size);
    Snapshot {
        screen: rect(0, 0, 1920, 1080),
        active_window: None,
        windows: vec![WindowInfo {
            window: WINDOW,
            frame,
            client,
            extents: None,
            state,
            membership: WindowMembership::One(WorkspaceId::new(0)),
            output: None,
        }],
        workspace: WorkspaceId::new(0),
        workspaces: vec![WorkspaceId::new(0)],
        elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
        workspace_names: vec![String::new()],
        workspace_keys: Vec::new(),
        outputs: Vec::new(),
    }
}

#[test]
fn transport_reply_without_a_frame_is_pending_confirmation() {
    let (driver, peer) = open(&[]);
    script(&peer, [applied_frame(None)]);
    let result = driver.request(WINDOW, rect(0, 0, 400, 300)).unwrap();
    assert!(result.is_pending(), "{result:?}");
    assert_eq!(peer.lock().unwrap().watches_ended, 1);
}

#[test]
fn settle_takes_a_matching_first_read_once_no_correction_follows() {
    let (driver, peer) = open(&[]);
    let target = rect(0, 0, 400, 300);
    script(&peer, [applied_frame(Some(target))]);
    let result = driver.request(WINDOW, target).unwrap();
    assert_eq!(
        result.observed().map(|o| o.status),
        Some(GeometryStatus::Applied)
    );
    assert!(result.is_applied());
}

#[test]
fn settle_treats_the_first_read_as_provisional_and_takes_the_correction() {
    let (driver, peer) = open(&[]);
    let target = rect(0, 0, 400, 300);
    let corrected = rect(0, 0, 420, 300);
    script(&peer, [applied_frame(Some(target))]);
    peer.lock().unwrap().signals.extend([
        BridgeSignal::State(Observation::Focus { window_id: None }),
        BridgeSignal::Frame {
            window: WindowId::new(99),
            frame: target,
        },
        BridgeSignal::Frame {
            window: WINDOW,
            frame: corrected,
        },
    ]);
    let result = driver.request(WINDOW, target).unwrap();
    let outcome = result.observed().copied().unwrap();
    assert_eq!(outcome.effective, corrected);
    assert_eq!(outcome.status, GeometryStatus::Clamped);
    assert!(outcome.signalled_at.is_some());
}

#[test]
fn settle_confirms_a_state_a_later_signal_shows() {
    let (driver, peer) = open(&[]);
    script(
        &peer,
        [applied_state(Observation::Focus { window_id: Some(3) })],
    );
    peer.lock()
        .unwrap()
        .signals
        .push_back(BridgeSignal::State(Observation::Focus {
            window_id: Some(WINDOW.raw()),
        }));
    assert!(driver.focus(WINDOW).unwrap().is_applied());
    assert_eq!(peer.lock().unwrap().watches_ended, 1);
}

#[test]
fn settle_leaves_a_state_no_signal_shows_unconfirmed() {
    let (driver, peer) = open(&[]);
    script(
        &peer,
        [applied_state(Observation::Sticky {
            on_all_workspaces: false,
        })],
    );
    assert_eq!(
        driver.set_window_sticky(WINDOW, true).unwrap(),
        OperationResult::unconfirmed()
    );
}

#[test]
fn transport_reports_why_a_command_got_no_reply() {
    let (driver, peer) = open(&[]);
    script(
        &peer,
        [
            Err(Unanswered::TimedOut),
            Err(Unanswered::Unavailable),
            Err(Unanswered::Refused(DiagnosticCode::StaleEpoch)),
        ],
    );
    assert_eq!(driver.focus(WINDOW).unwrap(), OperationResult::timed_out());
    assert!(matches!(
        driver.minimize_window(WINDOW).unwrap(),
        OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable
        }
    ));
    assert_eq!(
        driver.request(WINDOW, rect(0, 0, 10, 10)).unwrap(),
        OperationResult::Denied {
            reason: DiagnosticCode::StaleEpoch
        }
    );
}

#[test]
fn transport_maps_a_denial_through_the_peer_reason_table() {
    let (driver, peer) = open(&[]);
    peer.lock().unwrap().denial = Some(DiagnosticCode::WorkspaceNotFound);
    script(
        &peer,
        [Ok(OperationReply::Denied {
            operation_id: 0,
            reason: "unknown workspace".to_owned(),
        })],
    );
    assert_eq!(
        driver.activate(WorkspaceId::new(4)).unwrap(),
        OperationResult::Denied {
            reason: DiagnosticCode::WorkspaceNotFound
        }
    );
}

#[test]
fn transport_reads_a_kept_border_as_the_client_side_refusal() {
    let (driver, peer) = open(&[]);
    script(
        &peer,
        [applied_state(Observation::Decoration {
            hidden: false,
            ours: false,
        })],
    );
    assert!(matches!(
        driver.set_decorations(WINDOW, Decorations::Hidden),
        Err(BackendError::DecorationsRefused {
            reason: DecorationRefusal::ClientSide,
            ..
        })
    ));
}

#[test]
fn transport_sends_every_mutation_as_its_command() {
    let (driver, peer) = open(&[]);
    let ws = WorkspaceId::new(2);
    driver.focus(WINDOW).unwrap();
    driver.activate(ws).unwrap();
    driver.move_window_to(WINDOW, ws).unwrap();
    driver.set_window_sticky(WINDOW, true).unwrap();
    driver.maximize_window(WINDOW).unwrap();
    driver.unmaximize(WINDOW).unwrap();
    driver.minimize_window(WINDOW).unwrap();
    driver.set_fullscreen(WINDOW, true).unwrap();
    driver
        .set_decorations(WINDOW, Decorations::Restored)
        .unwrap();
    let sent: Vec<_> = peer.lock().unwrap().sent.iter().map(|s| s.0).collect();
    let window = WINDOW;
    assert_eq!(
        sent,
        vec![
            BridgeCommand::Focus { window },
            BridgeCommand::ActivateWorkspace { workspace: ws },
            BridgeCommand::MoveToWorkspace {
                window,
                workspace: ws
            },
            BridgeCommand::SetSticky {
                window,
                sticky: true
            },
            BridgeCommand::SetMaximized {
                window,
                maximized: true
            },
            BridgeCommand::SetMaximized {
                window,
                maximized: false
            },
            BridgeCommand::Minimize { window },
            BridgeCommand::SetFullscreen {
                window,
                fullscreen: true
            },
            BridgeCommand::SetDecorations {
                window,
                decorations: Decorations::Restored
            },
        ]
    );
}

#[test]
fn geometry_keeps_the_window_epoch_until_a_new_snapshot_after_restart() {
    let (driver, peer) = open(&[]);
    let frame = rect(0, 0, 500, 400);
    let moved = rect(40, 40, 500, 400);
    peer.lock().unwrap().snapshot = Some(snapshot_with(frame, false, false));
    driver.snapshot().unwrap();

    peer.lock().unwrap().epoch = 8;
    driver.request(WINDOW, moved).unwrap();

    // The replacement peer can reuse the same window number.
    peer.lock().unwrap().snapshot = Some(snapshot_with(frame, false, false));
    driver.snapshot().unwrap();
    driver.request(WINDOW, moved).unwrap();

    let peer = peer.lock().unwrap();
    assert_eq!(peer.sent.len(), 2);
    assert_eq!(peer.sent[0].1, 7);
    assert_eq!(peer.sent[1].1, 8);
}

#[test]
fn preapply_refuses_a_fullscreen_window_without_sending() {
    let (driver, peer) = open(&[]);
    peer.lock().unwrap().snapshot = Some(snapshot_with(rect(0, 0, 500, 400), true, false));
    driver.snapshot().unwrap();
    assert_eq!(
        driver.request(WINDOW, rect(10, 10, 300, 300)).unwrap(),
        OperationResult::Denied {
            reason: DiagnosticCode::WindowFullscreen
        }
    );
    assert!(peer.lock().unwrap().sent.is_empty());
}

#[test]
fn preapply_refuses_a_new_size_for_a_fixed_size_window_but_sends_a_move() {
    let (driver, peer) = open(&[]);
    peer.lock().unwrap().snapshot = Some(snapshot_with(rect(0, 0, 500, 400), false, true));
    driver.snapshot().unwrap();
    assert_eq!(
        driver.request(WINDOW, rect(0, 0, 300, 300)).unwrap(),
        OperationResult::Denied {
            reason: DiagnosticCode::WindowFixed
        }
    );
    let moved = rect(40, 40, 500, 400);
    driver.request(WINDOW, moved).unwrap();
    let sent = peer.lock().unwrap().sent.clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        sent[0].0,
        BridgeCommand::SetGeometry {
            window: WINDOW,
            target: moved
        }
    );
}

#[test]
fn preapply_clamps_to_the_size_limits_and_reports_the_clamp() {
    let (driver, peer) = open(&[]);
    {
        let mut peer = peer.lock().unwrap();
        peer.snapshot = Some(snapshot_with(rect(0, 0, 500, 400), false, false));
        peer.metadata = Some(WindowMetadata {
            minimum_size: Some(MinimumClientSize {
                width: 300,
                height: 300,
            }),
            ..WindowMetadata::default()
        });
    }
    driver.snapshot().unwrap();
    // The client minimum plus the 10 x 20 px decoration.
    let sent = rect(0, 0, 310, 320);
    script(&peer, [applied_frame(Some(sent))]);
    let requested = rect(0, 0, 100, 100);
    let result = driver.request(WINDOW, requested).unwrap();
    assert_eq!(
        peer.lock().unwrap().sent[0].0,
        BridgeCommand::SetGeometry {
            window: WINDOW,
            target: sent
        }
    );
    let outcome = result.observed().copied().unwrap();
    assert_eq!(
        (outcome.requested, outcome.effective, outcome.status),
        (requested, sent, GeometryStatus::Clamped)
    );
    assert!(!result.is_applied());
}

#[test]
fn preapply_sends_a_window_the_snapshot_did_not_carry_as_asked() {
    let (driver, peer) = open(&[]);
    let target = rect(0, 0, 1, 1);
    driver.request(WINDOW, target).unwrap();
    assert_eq!(
        peer.lock().unwrap().sent[0].0,
        BridgeCommand::SetGeometry {
            window: WINDOW,
            target
        }
    );
}

#[test]
fn a_reply_that_observes_something_else_confirms_nothing() {
    let (driver, peer) = open(&[]);
    script(&peer, [applied_frame(Some(rect(0, 0, 100, 100)))]);
    assert_eq!(
        driver.set_window_sticky(WINDOW, true).unwrap(),
        OperationResult::unconfirmed()
    );
}
