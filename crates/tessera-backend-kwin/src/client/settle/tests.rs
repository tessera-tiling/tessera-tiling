// SPDX-License-Identifier: GPL-3.0-or-later
//! Daemon-owned settlement against a script that answers at once and pushes later changes.

use std::thread;

use tessera_backend::facets::{FocusOutcome, GeometryStatus};
use tessera_backend_bridge::{Observation, WireRect};
use tessera_core::geometry::Rect;

use std::sync::Arc;

use futures_lite::future;
use tessera_backend::capabilities::OperationSet;

use super::*;
use crate::client::bridge::KwinBridgeClient;
use crate::protocol::{KWinEvent, KWinResponse};
use crate::service::Session;
use crate::session::KwinPlatform;
use tessera_backend::operation::{OperationId, OperationResult};
use tessera_backend_bridge::{
    CompositorPlatform, OperationReply, submit_and_observe_geometry, submit_focus,
};

const EPOCH: u64 = 3;

/// The bridge transport over `client`, as the session driver gets it.
fn transport(client: &Arc<KWinIpcClient>) -> KwinBridgeClient {
    KwinPlatform::from(Arc::clone(client)).bridge_client()
}
const WINDOW: u64 = 9;

fn rect(x: i32, width: u32) -> Rect {
    Rect::new(x, 0, width, 300).expect("fixture rect")
}

/// A client connected to a session that announced every operation, with `WINDOW` last
/// seen at `start`.
fn connected(start: Rect) -> (Arc<KWinIpcClient>, Arc<Session>) {
    let client = Arc::new(KWinIpcClient::new());
    let session = Arc::new(Session::new(EPOCH, ":1.42".to_owned()));
    {
        let mut state = client.shared.state();
        state.epoch = EPOCH;
        state.session = Some(Arc::clone(&session));
        state.announced = OperationSet::all();
        state.gate.set_frame(WINDOW, start);
    }
    (client, session)
}

/// The script: takes the one command, answers it with `reply`, then pushes `events`.
fn script(
    client: &KWinIpcClient,
    session: &Arc<Session>,
    reply: OperationReply,
    events: Vec<KWinEvent>,
) -> thread::JoinHandle<()> {
    let shared = Arc::clone(&client.shared);
    let session = Arc::clone(session);
    thread::spawn(move || {
        let _command = future::block_on(session.command_rx.recv()).expect("a command");
        session
            .response_tx
            .try_send(KWinResponse::OperationOutcome(reply))
            .expect("the answer is taken");
        for event in events {
            let mut state = shared.state();
            shared.accept_event(&mut state, event);
        }
    })
}

fn frame_changed(seq: u64, frame: Rect) -> KWinEvent {
    KWinEvent::WindowFrameChanged {
        seq,
        epoch: EPOCH,
        window_id: WINDOW,
        window_type: tessera_backend_bridge::WireWindowType::Normal,
        frame: Some(WireRect::from_rect(frame)),
    }
}

fn applied(frame: Rect) -> OperationReply {
    OperationReply::Applied {
        operation_id: 1,
        observed_frame: Some(WireRect::from_rect(frame)),
        signal_monotonic_us: None,
    }
}

/// A Wayland client commits a resize after the script answered: the daemon waits for
/// the frame signal, the script holds no deadline.
#[test]
fn a_delayed_wayland_commit_is_applied_on_its_frame_signal() {
    let (start, target) = (rect(0, 400), rect(10, 800));
    let (client, session) = connected(start);
    let peer = script(
        &client,
        &session,
        applied(start),
        vec![frame_changed(1, target)],
    );
    let result = submit_and_observe_geometry(
        &mut transport(&client),
        EPOCH,
        OperationId::FIRST,
        WindowId::new(WINDOW),
        target,
    )
    .expect("submitted");
    peer.join().expect("script");
    let OperationResult::Applied { observed, .. } = result else {
        panic!("expected Applied, got {result:?}");
    };
    assert_eq!(observed.status, GeometryStatus::Applied);
    assert_eq!(observed.effective, target);
}

/// An X11 client under KWin: the requested frame reads back at once, then the client
/// corrects it. The correction is the effective frame, never the provisional write.
#[test]
fn a_correction_after_a_matching_xwayland_frame_is_clamped() {
    let (start, target, corrected) = (rect(0, 400), rect(10, 800), rect(10, 900));
    let (client, session) = connected(start);
    let peer = script(
        &client,
        &session,
        applied(target),
        vec![frame_changed(1, target), frame_changed(2, corrected)],
    );
    let result = submit_and_observe_geometry(
        &mut transport(&client),
        EPOCH,
        OperationId::FIRST,
        WindowId::new(WINDOW),
        target,
    )
    .expect("submitted");
    peer.join().expect("script");
    let OperationResult::Partial {
        observed: Some(observed),
        ..
    } = result
    else {
        panic!("expected a clamped partial, got {result:?}");
    };
    assert_eq!(observed.status, GeometryStatus::Clamped);
    assert_eq!(observed.effective, corrected);
}

/// A state the script reports later through an observation settles the command; an
/// observation of another command is not its answer.
#[test]
fn a_focus_is_applied_on_its_own_observation_only() {
    let (client, session) = connected(rect(0, 400));
    let observed = |seq, operation_id, window_id| KWinEvent::OperationObserved {
        seq,
        epoch: EPOCH,
        operation_id,
        observed: Observation::Focus {
            window_id: Some(window_id),
        },
    };
    let peer = script(
        &client,
        &session,
        OperationReply::AppliedState {
            operation_id: 1,
            observed: Observation::Focus { window_id: None },
            unchanged: false,
        },
        vec![observed(1, 7, WINDOW), observed(2, 1, WINDOW)],
    );
    let result = submit_focus(
        &mut transport(&client),
        EPOCH,
        OperationId::FIRST,
        WindowId::new(WINDOW),
    )
    .expect("submitted");
    peer.join().expect("script");
    assert!(
        matches!(
            result,
            OperationResult::Applied {
                observed: FocusOutcome::Executed { .. },
                ..
            }
        ),
        "got {result:?}"
    );
    assert!(
        client.shared.state().watch.is_none(),
        "the watch is released"
    );
}

/// A stale observation of the command before, or nothing at all, never confirms: the
/// daemon's budget ends the wait and the focus is unconfirmed.
#[test]
fn a_stale_reply_never_settles_a_new_request() {
    let (client, session) = connected(rect(0, 400));
    let peer = script(
        &client,
        &session,
        OperationReply::AppliedState {
            operation_id: 1,
            observed: Observation::Focus { window_id: None },
            unchanged: false,
        },
        vec![KWinEvent::OperationObserved {
            seq: 1,
            epoch: EPOCH,
            operation_id: 0,
            observed: Observation::Focus {
                window_id: Some(WINDOW),
            },
        }],
    );
    let result = submit_focus(
        &mut transport(&client),
        EPOCH,
        OperationId::FIRST,
        WindowId::new(WINDOW),
    )
    .expect("submitted");
    peer.join().expect("script");
    assert_eq!(result, OperationResult::unconfirmed());
}

/// An observation is the settling command's, never an event the app reads.
#[test]
fn an_observation_is_not_queued_for_the_app() {
    let (client, _session) = connected(rect(0, 400));
    {
        let mut state = client.shared.state();
        client.shared.accept_event(
            &mut state,
            KWinEvent::OperationObserved {
                seq: 1,
                epoch: EPOCH,
                operation_id: 4,
                observed: Observation::Focus { window_id: None },
            },
        );
    }
    assert!(client.drain_events().is_empty());
}

#[test]
fn sequence_gap_invalidates_the_script_session() {
    use tessera_backend_bridge::CompositorBridgeClient;
    let (client, _session) = connected(rect(0, 100));
    client
        .shared
        .accept_event(&mut client.shared.state(), frame_changed(2, rect(5, 100)));
    let events = transport(&client).drain_events().unwrap();
    assert!(matches!(
        events.as_slice(),
        [tessera_backend::BackendEvent::SessionInvalidated {
            reason: tessera_backend::SessionInvalidation::EventLoss,
            ..
        }]
    ));
}
