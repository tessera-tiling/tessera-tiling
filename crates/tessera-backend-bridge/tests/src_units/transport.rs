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
fn twenty_unmatched_frames_return_without_waiting_for_settlement() {
    use tessera_backend::operation::Clock;

    let (driver, peer) = open(&[]);
    let target = rect(0, 0, 400, 300);
    let clamped = rect(0, 0, 390, 290);
    script(&peer, (0..20).map(|_| applied_frame(Some(clamped))));
    let clock = peer.lock().unwrap().clock.clone();
    let started = clock.now();

    for id in 1..=20 {
        let result = driver.request(WindowId::new(id), target).unwrap();
        assert!(result.is_pending(), "window {id} returned {result:?}");
    }

    assert_eq!(clock.now(), started);
}

#[test]
fn a_provisional_match_yields_to_a_later_clamped_frame() {
    use tessera_backend::{BackendEvent, timing::BackendTimings};

    let (driver, peer) = open(&[]);
    let initial = rect(0, 0, 500, 400);
    let target = rect(10, 10, 300, 300);
    let corrected = rect(10, 10, 290, 290);
    peer.lock().unwrap().snapshot = Some(snapshot_with(initial, false, false));
    driver.snapshot().unwrap();
    script(&peer, [applied_frame(Some(target))]);
    assert!(driver.request(WINDOW, target).unwrap().is_pending());
    peer.lock()
        .unwrap()
        .events
        .push(BackendEvent::WindowFrameChanged {
            window: WINDOW,
            frame: corrected,
        });
    assert!(
        driver
            .tick()
            .unwrap()
            .events
            .iter()
            .all(|event| !matches!(event, BackendEvent::GeometryReconciled(_)))
    );
    peer.lock()
        .unwrap()
        .clock
        .advance(BackendTimings::DEFAULT.frame_settle);
    let tick = driver.tick().unwrap();
    let outcome = tick
        .events
        .iter()
        .find_map(|event| match event {
            BackendEvent::GeometryReconciled(outcome) => Some(outcome),
            _ => None,
        })
        .expect("the correction is reconciled at the deadline");
    assert_eq!(
        (outcome.effective, outcome.status),
        (corrected, GeometryStatus::Clamped)
    );
}

#[test]
fn a_missing_signal_settles_once_at_the_frame_deadline() {
    use tessera_backend::registry::BackendEvent;
    use tessera_backend::timing::BackendTimings;

    let (driver, peer) = open(&[]);
    let initial = rect(0, 0, 500, 400);
    let target = rect(10, 10, 300, 300);
    peer.lock().unwrap().snapshot = Some(snapshot_with(initial, false, false));
    driver.snapshot().unwrap();
    script(&peer, [applied_frame(Some(initial))]);
    assert!(driver.request(WINDOW, target).unwrap().is_pending());

    peer.lock()
        .unwrap()
        .clock
        .advance(BackendTimings::DEFAULT.frame_settle);
    let tick = driver.tick().unwrap();
    let outcomes: Vec<_> = tick
        .events
        .iter()
        .filter_map(|event| match event {
            BackendEvent::GeometryReconciled(outcome) => Some(outcome),
            _ => None,
        })
        .collect();
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].effective, initial);
    assert!(
        driver
            .tick()
            .unwrap()
            .events
            .iter()
            .all(|event| !matches!(event, BackendEvent::GeometryReconciled(_)))
    );
}

#[test]
fn replacing_a_request_reports_the_previous_outcome_once() {
    use tessera_backend::BackendEvent;

    let (driver, peer) = open(&[]);
    let initial = rect(0, 0, 500, 400);
    let first = rect(10, 10, 300, 300);
    let second = rect(20, 20, 250, 250);
    peer.lock().unwrap().snapshot = Some(snapshot_with(initial, false, false));
    driver.snapshot().unwrap();
    script(
        &peer,
        [applied_frame(Some(initial)), applied_frame(Some(initial))],
    );
    assert!(driver.request(WINDOW, first).unwrap().is_pending());
    assert!(driver.request(WINDOW, second).unwrap().is_pending());
    let tick = driver.tick().unwrap();
    let outcomes: Vec<_> = tick
        .events
        .iter()
        .filter_map(|event| match event {
            BackendEvent::GeometryReconciled(outcome) if outcome.requested == first => {
                Some(outcome)
            }
            _ => None,
        })
        .collect();
    assert_eq!(outcomes.len(), 1);
    assert_eq!(outcomes[0].effective, initial);
    assert!(driver.tick().unwrap().events.iter().all(|event| !matches!(event, BackendEvent::GeometryReconciled(outcome) if outcome.requested == first)));
}

#[test]
fn a_lost_session_does_not_reconcile_an_old_window_in_a_new_epoch() {
    use tessera_backend::{BackendEvent, timing::BackendTimings};

    let (driver, peer) = open(&[]);
    let initial = rect(0, 0, 500, 400);
    peer.lock().unwrap().snapshot = Some(snapshot_with(initial, false, false));
    driver.snapshot().unwrap();
    script(&peer, [applied_frame(Some(initial))]);
    assert!(
        driver
            .request(WINDOW, rect(10, 10, 300, 300))
            .unwrap()
            .is_pending()
    );
    peer.lock().unwrap().disconnected = true;
    driver.tick().unwrap();
    {
        let mut peer = peer.lock().unwrap();
        peer.disconnected = false;
        peer.epoch += 1;
        peer.clock.advance(BackendTimings::DEFAULT.frame_settle);
    }
    assert!(
        driver
            .tick()
            .unwrap()
            .events
            .iter()
            .all(|event| !matches!(event, BackendEvent::GeometryReconciled(_)))
    );
}

#[test]
fn settle_takes_a_matching_first_read_once_no_correction_follows() {
    let (driver, peer) = open(&[]);
    let target = rect(0, 0, 400, 300);
    let initial = rect(0, 0, 500, 400);
    peer.lock().unwrap().snapshot = Some(snapshot_with(initial, false, false));
    driver.snapshot().unwrap();
    script(&peer, [applied_frame(Some(target))]);
    assert!(driver.request(WINDOW, target).unwrap().is_pending());
    assert!(
        driver
            .tick()
            .unwrap()
            .events
            .iter()
            .all(|e| !matches!(e, tessera_backend::BackendEvent::GeometryReconciled(_)))
    );
    peer.lock()
        .unwrap()
        .clock
        .advance(tessera_backend::timing::BackendTimings::DEFAULT.settle);
    assert!(driver.tick().unwrap().events.iter().any(|e| matches!(e, tessera_backend::BackendEvent::GeometryReconciled(outcome) if outcome.effective == target && outcome.status == GeometryStatus::Applied)));
}

#[test]
fn settle_treats_the_first_read_as_provisional_and_takes_the_correction() {
    use tessera_backend::{BackendEvent, timing::BackendTimings};
    let (driver, peer) = open(&[]);
    let target = rect(0, 0, 400, 300);
    let corrected = rect(0, 0, 420, 300);
    let initial = rect(0, 0, 500, 400);
    peer.lock().unwrap().snapshot = Some(snapshot_with(initial, false, false));
    driver.snapshot().unwrap();
    script(&peer, [applied_frame(Some(target))]);
    assert!(driver.request(WINDOW, target).unwrap().is_pending());
    peer.lock().unwrap().events.extend([
        BackendEvent::WindowFrameChanged {
            window: WindowId::new(99),
            frame: target,
        },
        BackendEvent::WindowFrameChanged {
            window: WINDOW,
            frame: corrected,
        },
    ]);
    assert!(
        driver
            .tick()
            .unwrap()
            .events
            .iter()
            .all(|e| !matches!(e, BackendEvent::GeometryReconciled(_)))
    );
    peer.lock()
        .unwrap()
        .clock
        .advance(BackendTimings::DEFAULT.frame_settle);
    let outcome = driver
        .tick()
        .unwrap()
        .events
        .into_iter()
        .find_map(|event| match event {
            BackendEvent::GeometryReconciled(outcome) => Some(outcome),
            _ => None,
        })
        .expect("deadline settled the corrected frame");
    assert_eq!(outcome.effective, corrected);
    assert_eq!(outcome.status, GeometryStatus::Clamped);
    assert!(outcome.signalled_at.is_some());
}

#[test]
fn replaying_a_frame_received_before_the_reply_cannot_rewind_settlement() {
    use tessera_backend::{BackendEvent, timing::BackendTimings};
    let (driver, peer) = open(&[]);
    let old = rect(0, 0, 500, 400);
    let target = rect(10, 10, 300, 300);
    peer.lock().unwrap().snapshot = Some(snapshot_with(old, false, false));
    driver.snapshot().unwrap();
    peer.lock()
        .unwrap()
        .already_ingested_events
        .push(BackendEvent::WindowFrameChanged {
            window: WINDOW,
            frame: old,
        });
    script(&peer, [applied_frame(Some(target))]);
    assert!(driver.request(WINDOW, target).unwrap().is_pending());
    peer.lock()
        .unwrap()
        .clock
        .advance(BackendTimings::DEFAULT.settle);
    let events = driver.tick().unwrap().events;
    assert!(events.into_iter().any(|event| matches!(event, BackendEvent::GeometryReconciled(outcome) if outcome.effective == target && outcome.status == GeometryStatus::Applied)));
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
    assert!(driver.request(WINDOW, requested).unwrap().is_pending());
    assert_eq!(
        peer.lock().unwrap().sent[0].0,
        BridgeCommand::SetGeometry {
            window: WINDOW,
            target: sent
        }
    );
    peer.lock()
        .unwrap()
        .clock
        .advance(tessera_backend::timing::BackendTimings::DEFAULT.settle);
    let outcome = driver
        .tick()
        .unwrap()
        .events
        .into_iter()
        .find_map(|event| match event {
            tessera_backend::BackendEvent::GeometryReconciled(outcome) => Some(outcome),
            _ => None,
        })
        .expect("the bounded target settled");
    assert_eq!(
        (outcome.requested, outcome.effective, outcome.status),
        (requested, sent, GeometryStatus::Clamped)
    );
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

#[test]
fn retrying_the_same_pending_frame_does_not_send_a_second_command() {
    use std::time::Duration;

    let (driver, peer) = open(&[]);
    let target = rect(10, 10, 300, 300);
    let changed = rect(20, 20, 250, 250);
    let initial = rect(0, 0, 500, 400);
    peer.lock().unwrap().snapshot = Some(snapshot_with(initial, false, false));
    driver.snapshot().unwrap();
    script(&peer, [applied_frame(None), applied_frame(None)]);
    let OperationResult::PendingConfirmation { deadline, .. } =
        driver.request(WINDOW, target).unwrap()
    else {
        panic!("the peer did not report a frame");
    };
    peer.lock()
        .unwrap()
        .clock
        .advance(Duration::from_millis(500));
    assert!(
        matches!(driver.request(WINDOW, target).unwrap(), OperationResult::PendingConfirmation { deadline: retry, .. } if retry == deadline)
    );
    assert_eq!(peer.lock().unwrap().sent.len(), 1);
    assert!(driver.request(WINDOW, changed).unwrap().is_pending());
    assert_eq!(peer.lock().unwrap().sent.len(), 2);
}

#[test]
fn an_unobserved_frame_expires_without_a_geometry_event_or_another_wake() {
    use tessera_backend::{BackendEvent, operation::Clock, timing::BackendTimings};

    let (driver, peer) = open(&[]);
    let initial = rect(0, 0, 500, 400);
    peer.lock().unwrap().snapshot = Some(snapshot_with(initial, false, false));
    driver.snapshot().unwrap();
    let clock = peer.lock().unwrap().clock.clone();
    script(&peer, [applied_frame(None)]);
    assert!(
        driver
            .request(WINDOW, rect(10, 10, 300, 300))
            .unwrap()
            .is_pending()
    );
    assert_eq!(
        driver.next_deadline(),
        Some(clock.now() + BackendTimings::DEFAULT.frame_settle)
    );
    clock.advance(BackendTimings::DEFAULT.frame_settle);
    let tick = driver.tick().unwrap();
    assert!(
        tick.events
            .iter()
            .all(|event| !matches!(event, BackendEvent::GeometryReconciled(_)))
    );
    assert_eq!(driver.next_deadline(), None);
}
