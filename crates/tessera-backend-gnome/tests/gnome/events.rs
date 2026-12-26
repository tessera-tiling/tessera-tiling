// SPDX-License-Identifier: GPL-3.0-or-later
//! Event sequencing, interleaving, backlog bounds and invalidation.

use std::os::unix::net::UnixStream;
use std::thread;
use tessera_backend::IpcFault;
use tessera_backend_bridge::{submit_and_observe_geometry, submit_focus};
use tessera_backend_gnome::doubles::transport::submitted;

use tessera_backend::EVENT_QUEUE_LIMIT;
use tessera_backend::SessionInvalidation;
use tessera_backend::operation::{DiagnosticCode, OperationId, OperationResult};
use tessera_backend::registry::{BackendEvent, BackendFactory};
use tessera_backend_bridge::WireRect;
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::WindowId;

use crate::support::MockPeerVerifier;
use crate::support::scripted_peer::ScriptedPeer;
use crate::{contract_output, window_dto};
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::doubles::dto::rect as r;
use tessera_backend_gnome::doubles::peer::{ack_handshake, send};
use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::protocol::{
    GnomeCommand, GnomeEvent, GnomeResponse, GnomeSnapshotPage, OperationReply,
};
use tessera_backend_gnome::transport::{UnixTransport, read_frame, write_frame};

/// 7. Event sequence gap gates mutations until resnapshot
#[test]
fn sequence_gap_gates_mutations_until_resnapshot() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");

    let server_thread = thread::spawn(move || {
        // Handshake
        let epoch = ack_handshake(&mut server_sock, None);

        // When resnapshot is requested later, serve an empty snapshot
        let req_bytes = read_frame(&mut server_sock).expect("read resnapshot");
        let _cmd: GnomeCommand = GnomeCommand::from_frame(&req_bytes)
            .map(|(command, _)| command)
            .unwrap();
        let resp = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
            epoch,
            page_index: 0,
            total_pages: 1,
            windows: vec![],
            outputs: vec![contract_output()],
            active_workspace: 1,
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: None,
        });
        write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).unwrap();
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    let transport = UnixTransport::new(client_sock);

    client.connect(transport, &verifier, 1000).expect("connect");
    let epoch = client.epoch();

    // Event 1 (seq = 1) is fine
    client
        .ingest_event(GnomeEvent::WindowAppeared {
            seq: 1,
            epoch,
            window_id: 10,
        })
        .expect("event 1 ok");

    // Event 3 arrives next (gap! seq 2 was lost)
    let err = client
        .ingest_event(GnomeEvent::WindowAppeared {
            seq: 3,
            epoch,
            window_id: 11,
        })
        .unwrap_err();

    match err {
        GnomeIpcError::Fault(IpcFault::SequenceGap {
            expected_seq,
            observed_seq,
        }) => {
            assert_eq!(expected_seq, 2);
            assert_eq!(observed_seq, 3);
        }
        other => panic!("expected SequenceGap, got {other:?}"),
    }

    // Attempting a mutating operation while resnapshot is required is strictly gated
    let mut_err = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(0, 0, 100, 100),
        )
    })
    .unwrap_err();
    assert_eq!(mut_err, GnomeIpcError::Fault(IpcFault::ResnapshotRequired));

    // After a full snapshot fetch succeeds, the gate is lifted
    let _snapshot = client.fetch_snapshot().expect("resnapshot succeeds");

    server_thread.join().unwrap();
}

/// 7b. A window event interleaved before a move outcome is queued, not a serialization error
#[test]
fn interleaved_event_before_move_outcome_is_queued() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");

    let server_thread = thread::spawn(move || {
        let epoch = ack_handshake(&mut server_sock, None);

        let req_bytes = read_frame(&mut server_sock).expect("read move");
        let operation_id = match GnomeCommand::from_frame(&req_bytes)
            .map(|(command, _)| command)
            .unwrap()
        {
            GnomeCommand::MoveResizeWindow { operation_id, .. } => operation_id,
            _ => panic!("move"),
        };

        let frame = WireRect {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        };
        let event = GnomeEvent::WindowFrameChanged {
            seq: 1,
            epoch,
            window_id: 11,
            frame,
        };
        write_frame(&mut server_sock, &serde_json::to_vec(&event).unwrap()).unwrap();

        let outcome = GnomeResponse::OperationOutcome(OperationReply::Applied {
            operation_id,
            observed_frame: Some(frame),
            signal_monotonic_us: None,
        });
        write_frame(&mut server_sock, &serde_json::to_vec(&outcome).unwrap()).unwrap();
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    let transport = UnixTransport::new(client_sock);
    client.connect(transport, &verifier, 1000).expect("connect");
    let epoch = client.epoch();

    let result = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(0, 0, 100, 100),
        )
    })
    .expect("outcome is read past the interleaved event");
    assert!(matches!(result, OperationResult::Applied { .. }));

    let events = client.drain_events();
    assert_eq!(
        events,
        vec![GnomeEvent::WindowFrameChanged {
            seq: 1,
            epoch,
            window_id: 11,
            frame: WireRect {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            },
        }]
    );

    server_thread.join().unwrap();
}

/// 7c. A silent peer never answers a move: the deadline expires, the connection is dropped, and the outcome is unconfirmed.
#[test]
fn move_without_outcome_times_out_as_partial_and_disconnects() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();

    let server_thread = thread::spawn(move || {
        ack_handshake(&mut server_sock, None);
        read_frame(&mut server_sock).expect("read move");
        // Stay silent with the socket open until the client has given up.
        done_rx.recv().unwrap();
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .expect("connect");
    let epoch = client.epoch();

    let outcome = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(0, 0, 100, 100),
        )
    })
    .expect("timeout is reported as a partial outcome, not an error");

    assert!(matches!(
        outcome,
        OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::ConfirmationTimeout,
        }
    ));
    assert!(!client.is_connected());
    done_tx.send(()).unwrap();
    server_thread.join().unwrap();
}

/// A silent peer never confirms a state operation: the deadline expires, the connection
/// is dropped and the outcome is unconfirmed.
#[test]
fn state_operation_without_outcome_times_out_as_partial_and_disconnects() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();

    let server_thread = thread::spawn(move || {
        ack_handshake(&mut server_sock, None);
        read_frame(&mut server_sock).expect("read focus");
        done_rx.recv().unwrap();
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .expect("connect");
    let epoch = client.epoch();

    let outcome = submitted(&mut client, |t| {
        submit_focus(t, epoch, OperationId::FIRST, WindowId::new(10))
    })
    .expect("timeout is reported as a partial outcome, not an error");

    assert!(matches!(
        outcome,
        OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::ConfirmationTimeout,
        }
    ));
    assert!(!client.is_connected());
    done_tx.send(()).unwrap();
    server_thread.join().unwrap();
}

/// 7d. A flood of 4097 events before a move outcome exceeds the bound: the connection is dropped and the outcome is unconfirmed.
#[test]
fn interleaved_event_flood_before_move_outcome_is_capped_as_partial() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");

    let server_thread = thread::spawn(move || {
        let epoch = ack_handshake(&mut server_sock, None);
        read_frame(&mut server_sock).expect("read move");
        for seq in 1..=4097u64 {
            let event = GnomeEvent::WindowAppeared {
                seq,
                epoch,
                window_id: 10,
            };
            // The client drops the socket at the limit; later writes fail by design.
            if write_frame(&mut server_sock, &serde_json::to_vec(&event).unwrap()).is_err() {
                break;
            }
        }
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .expect("connect");
    let epoch = client.epoch();

    let outcome = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(0, 0, 100, 100),
        )
    })
    .expect("event limit is reported as a partial outcome, not an error");

    assert!(matches!(
        outcome,
        OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::ConfirmationTimeout,
        }
    ));
    assert!(!client.is_connected());
    server_thread.join().unwrap();
}

/// 2. A window event interleaved before the snapshot page is queued, not a serialization error.
#[test]
fn interleaved_event_before_snapshot_page_is_queued() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");

    let server_thread = thread::spawn(move || {
        let epoch = ack_handshake(&mut server_sock, None);

        read_frame(&mut server_sock).expect("read snapshot request");
        let event = GnomeEvent::WindowAppeared {
            seq: 1,
            epoch,
            window_id: 10,
        };
        write_frame(&mut server_sock, &serde_json::to_vec(&event).unwrap()).unwrap();
        let resp = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
            epoch,
            page_index: 0,
            total_pages: 1,
            windows: vec![window_dto(10)],
            outputs: vec![contract_output()],
            active_workspace: 1,
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: None,
        });
        write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).unwrap();
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .expect("connect");
    let epoch = client.epoch();

    let snapshot = client
        .fetch_snapshot()
        .expect("page is read past the interleaved event");
    assert_eq!(snapshot.windows.len(), 1);
    assert_eq!(
        client.drain_events(),
        vec![GnomeEvent::WindowAppeared {
            seq: 1,
            epoch,
            window_id: 10,
        }]
    );
    server_thread.join().unwrap();
}

/// 3. 300 events before a move outcome are all drained: the bound is not the old 256 backlog cap.
#[test]
fn three_hundred_events_before_move_outcome_are_applied_and_drained() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");

    let server_thread = thread::spawn(move || {
        let epoch = ack_handshake(&mut server_sock, None);

        let req_bytes = read_frame(&mut server_sock).expect("read move");
        let operation_id = match GnomeCommand::from_frame(&req_bytes)
            .map(|(command, _)| command)
            .unwrap()
        {
            GnomeCommand::MoveResizeWindow { operation_id, .. } => operation_id,
            _ => panic!("move"),
        };

        for seq in 1..=300u64 {
            let event = GnomeEvent::WindowAppeared {
                seq,
                epoch,
                window_id: 10,
            };
            write_frame(&mut server_sock, &serde_json::to_vec(&event).unwrap()).unwrap();
        }
        let outcome = GnomeResponse::OperationOutcome(OperationReply::Applied {
            operation_id,
            observed_frame: Some(WireRect::new(0, 0, 100, 100)),
            signal_monotonic_us: None,
        });
        write_frame(&mut server_sock, &serde_json::to_vec(&outcome).unwrap()).unwrap();
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .expect("connect");
    let epoch = client.epoch();

    let result = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(0, 0, 100, 100),
        )
    })
    .expect("outcome is read past 300 interleaved events");
    assert!(matches!(result, OperationResult::Applied { .. }));

    let events = client.drain_events();
    assert_eq!(events.len(), 300);
    assert_eq!(
        events.last(),
        Some(&GnomeEvent::WindowAppeared {
            seq: 300,
            epoch,
            window_id: 10,
        })
    );
    server_thread.join().unwrap();
}

/// The backlog is bounded; an overflow drops the oldest and demands a resnapshot.
#[test]
fn gnome_event_backlog_is_bounded_and_an_overflow_demands_a_resnapshot() {
    // The peer stays up: a closed one is a lost connection, which disconnects the client.
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
    let (release, released) = std::sync::mpsc::channel::<()>();
    let server = thread::spawn(move || {
        ack_handshake(&mut server_sock, None);
        let _ = released.recv();
    });
    let mut client = GnomeIpcClient::new();
    client
        .connect(
            UnixTransport::new(client_sock),
            &MockPeerVerifier { reported_uid: 1000 },
            1000,
        )
        .expect("connect");
    let epoch = client.epoch();
    let total = EVENT_QUEUE_LIMIT as u64 + 10;
    for seq in 1..=total {
        client
            .ingest_event(GnomeEvent::WindowAppeared {
                seq,
                epoch,
                window_id: 10,
            })
            .expect("in-order event");
    }
    let events = client.drain_events();
    assert_eq!(events.len(), EVENT_QUEUE_LIMIT);
    assert_eq!(events.last().map(GnomeEvent::seq), Some(total));
    assert_eq!(events.first().map(GnomeEvent::seq), Some(11));
    assert_eq!(
        submitted(&mut client, |t| submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(10),
            r(0, 0, 100, 100)
        ))
        .unwrap_err(),
        GnomeIpcError::Fault(IpcFault::ResnapshotRequired)
    );
    drop(release);
    server.join().unwrap();
}

/// A replayed or out-of-order seq is refused and never rewinds the expected seq.
#[test]
fn gnome_replayed_seq_is_refused_without_rewinding_the_stream() {
    let mut client = GnomeIpcClient::new();
    let epoch = client.epoch();
    let appeared = |seq| GnomeEvent::WindowAppeared {
        seq,
        epoch,
        window_id: 10,
    };
    for seq in 1..=3 {
        client.ingest_event(appeared(seq)).expect("in order");
    }
    assert_eq!(
        client.ingest_event(appeared(2)).unwrap_err(),
        GnomeIpcError::Fault(IpcFault::SequenceGap {
            expected_seq: 4,
            observed_seq: 2
        })
    );
    client
        .ingest_event(appeared(4))
        .expect("stream not rewound");
    assert_eq!(client.drain_events().len(), 4, "the replay is not queued");
}

/// An event from another epoch is refused and leaves the sequence untouched.
#[test]
fn gnome_event_from_another_epoch_is_refused_and_does_not_advance_the_stream() {
    let mut client = GnomeIpcClient::new();
    let epoch = client.epoch();
    assert_eq!(
        client
            .ingest_event(GnomeEvent::WindowAppeared {
                seq: 1,
                epoch: epoch + 1,
                window_id: 10,
            })
            .unwrap_err(),
        GnomeIpcError::Fault(IpcFault::StaleEpoch {
            command_epoch: epoch + 1,
            active_epoch: epoch
        })
    );
    client
        .ingest_event(GnomeEvent::WindowAppeared {
            seq: 1,
            epoch,
            window_id: 10,
        })
        .expect("seq 1 of the active epoch");
}

/// A refused foreign-epoch event is not silently forgotten: mutations wait for a snapshot.
#[test]
fn a_foreign_epoch_event_gates_mutations_until_a_snapshot_is_read() {
    let (mut client, server) = snapshot_peer(vec![true]);
    let epoch = client.epoch();
    client
        .ingest_event(GnomeEvent::WindowAppeared {
            seq: 1,
            epoch: epoch + 1,
            window_id: 10,
        })
        .unwrap_err();

    let err = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(7),
            r(0, 0, 100, 100),
        )
    })
    .unwrap_err();
    assert_eq!(err, GnomeIpcError::Fault(IpcFault::ResnapshotRequired));

    client.fetch_snapshot().expect("a resnapshot");
    drop(client);
    server.join().unwrap();
}

/// A peer that acknowledges the handshake and then answers one snapshot request per entry of
/// `whole`: `true` with a whole page, `false` with a page of another epoch, which the client
/// rejects without dropping the connection.
fn snapshot_peer(whole: Vec<bool>) -> (GnomeIpcClient, thread::JoinHandle<()>) {
    ScriptedPeer::echoing().connect(move |peer, epoch| {
        for whole in whole {
            read_frame(peer).expect("read page request");
            let resp = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
                epoch: if whole { epoch } else { epoch + 1 },
                page_index: 0,
                total_pages: 1,
                windows: vec![window_dto(7)],
                outputs: vec![contract_output()],
                active_workspace: 1,
                workspaces_count: 1,
                workspace_keys: Vec::new(),
                focused_window: None,
            });
            send(peer, &resp);
        }
        // Stay connected until the client hangs up: a dropped link is an event of its own.
        let _ = read_frame(peer);
    })
}

fn invalidated(seq: u64, epoch: u64) -> GnomeEvent {
    GnomeEvent::SessionInvalidated {
        seq,
        epoch,
        reason: "shell restarted".to_owned(),
    }
}

/// The extension saying its world is gone is no weaker than a lost event: nothing mutates by an
/// id it named before until a snapshot was read after the invalidation.
#[test]
fn a_wire_invalidation_gates_mutations_until_a_snapshot_is_read() {
    let (mut client, server) = snapshot_peer(vec![true]);
    let epoch = client.epoch();
    client
        .ingest_event(invalidated(1, epoch))
        .expect("in sequence");

    let err = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(7),
            r(0, 0, 100, 100),
        )
    })
    .unwrap_err();
    assert_eq!(err, GnomeIpcError::Fault(IpcFault::ResnapshotRequired));

    client.fetch_snapshot().expect("a resnapshot");
    drop(client);
    server.join().unwrap();
}

/// An invalidation suspends the app until the driver says the inventory is whole again: one
/// `SnapshotReady`, after a snapshot that was read completely, never before.
#[test]
fn a_wire_invalidation_is_settled_by_the_next_complete_snapshot() {
    let (client, server) = snapshot_peer(vec![false, true]);
    let epoch = client.epoch();
    let adapter = GnomeWaylandAdapter::with_client(client);
    let driver = adapter.open(&adapter.probe()).expect("connected");
    adapter
        .client()
        .lock()
        .unwrap()
        .ingest_event(invalidated(1, epoch))
        .expect("in sequence");

    let events = driver.events().expect("events drain");
    assert!(
        matches!(
            events.as_slice(),
            [BackendEvent::SessionInvalidated {
                reason: SessionInvalidation::IntegrationLost,
                ..
            }]
        ),
        "{events:?}"
    );
    assert!(driver.events().expect("events drain").is_empty());

    // A snapshot that fails validates nothing: the page is of another epoch.
    assert!(driver.snapshot().is_err());
    assert!(driver.events().expect("events drain").is_empty());

    // A complete one does, once.
    driver.snapshot().expect("a complete snapshot");
    let ready = BackendEvent::SnapshotReady {
        epoch: SessionEpoch::from_raw(epoch).expect("a session epoch"),
        sequence: 1,
    };
    assert_eq!(driver.events().expect("events drain"), [ready]);
    assert!(driver.events().expect("events drain").is_empty());
    drop((driver, adapter));
    server.join().unwrap();
}
