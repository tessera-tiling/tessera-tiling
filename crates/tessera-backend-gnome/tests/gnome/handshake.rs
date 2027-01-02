// SPDX-License-Identifier: GPL-3.0-or-later
//! Handshake, peer admission and connection loss.

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::thread;
use tessera_backend::IpcFault;
use tessera_backend_bridge::{submit_and_observe_geometry, submit_focus};
use tessera_backend_gnome::doubles::transport::submitted;

use tessera_backend::operation::{DiagnosticCode, OperationId, OperationResult};
use tessera_backend::registry::{BackendError, BackendFactory, UnavailableReason};
use tessera_backend_bridge::MAX_FRAME_BYTES;
use tessera_backend_bridge::WireRect;
use tessera_core::layout::WindowId;

use crate::support::MockPeerVerifier;
use crate::support::scripted_peer::ScriptedPeer;
use crate::{contract_output, window_dto};
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::doubles::dto::rect as r;
use tessera_backend_gnome::doubles::peer::{ack_epoch, ack_handshake};
use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::protocol::{
    EXTENSION_UUID, GnomeCommand, GnomeResponse, GnomeSnapshotPage, HandshakePayload,
    OperationReply, PROTOCOL_VERSION,
};
use tessera_backend_gnome::transport::{UnixTransport, read_frame, write_frame};

/// 1. a_missing_extension_leaves_every_mutating_operation_unsupported
#[test]
fn a_missing_extension_leaves_every_mutating_operation_unsupported() {
    let adapter = GnomeWaylandAdapter::new();
    let probe = adapter.probe();

    // Absent extension leaves probe unavailable
    assert!(!probe.is_available());
    assert_eq!(
        probe.reason(),
        Some(&UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::ShellExtension
        })
    );

    // Attempting to open an absent extension returns an explicit Unavailable error
    match adapter.open(&probe) {
        Err(BackendError::UnavailableBackend { reason, .. }) => {
            assert_eq!(
                reason,
                UnavailableReason::IntegrationAbsent {
                    kind: tessera_backend::IntegrationKind::ShellExtension
                }
            );
        }
        Err(other) => panic!("expected UnavailableBackend, got {other:?}"),
        Ok(_) => panic!("expected open to fail when extension is absent"),
    }

    // Direct client without connection returns Unsupported with CapabilityUnavailable
    let mut client = GnomeIpcClient::new();
    let window = WindowId::new(101);
    let target = r(0, 0, 800, 600);
    let epoch = client.epoch();
    let res = submitted(&mut client, |t| {
        submit_and_observe_geometry(t, epoch, OperationId::FIRST, window, target)
    })
    .expect("returns result without transport panic");

    assert_eq!(
        res,
        OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable
        }
    );
    assert!(!res.is_applied());
}

/// 2. an_incompatible_extension_version_is_refused_with_its_reason
#[test]
fn an_incompatible_extension_version_is_refused_with_its_reason() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");

    let server_thread = thread::spawn(move || {
        let req_bytes = read_frame(&mut server_sock).expect("read request");
        let cmd: GnomeCommand = GnomeCommand::from_frame(&req_bytes)
            .map(|(command, _)| command)
            .expect("parse handshake");
        match cmd {
            GnomeCommand::Handshake(payload) => {
                assert_eq!(payload.protocol_version, PROTOCOL_VERSION);
                // Version 5 predates window parents and always-present state facts.
                let resp = GnomeResponse::HandshakeAck(HandshakePayload {
                    protocol_version: 5,
                    extension_uuid: EXTENSION_UUID.to_string(),
                    session_epoch: payload.session_epoch,
                    session_token: Some("t".to_string()),
                    role: None,
                    supported_operations: vec!["window_enumerate".to_string()],
                });
                let resp_bytes = serde_json::to_vec(&resp).unwrap();
                write_frame(&mut server_sock, &resp_bytes).expect("write ack");
            }
            other => panic!("expected Handshake, got {other:?}"),
        }
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    let transport = UnixTransport::new(client_sock);

    let err = client.connect(transport, &verifier, 1000).unwrap_err();
    let message = err.to_string();
    assert!(
        message.contains('5') && message.contains(&PROTOCOL_VERSION.to_string()),
        "{message}"
    );
    match err {
        GnomeIpcError::Fault(IpcFault::IncompatibleVersion { found, expected }) => {
            assert_eq!(found, 5);
            assert_eq!(expected, PROTOCOL_VERSION);
        }
        other => panic!("expected IncompatibleVersion, got {other:?}"),
    }

    // Disconnected state remains
    assert!(!client.is_connected());

    server_thread.join().unwrap();
}

/// A handshake refused with Incompatible protocol version maps to IncompatibleVersion.
#[test]
fn a_refused_handshake_with_incompatible_version_maps_to_incompatible_version_error() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");

    let server_thread = thread::spawn(move || {
        let req_bytes = read_frame(&mut server_sock).expect("read request");
        let cmd: GnomeCommand = GnomeCommand::from_frame(&req_bytes)
            .map(|(command, _)| command)
            .expect("parse handshake");
        match cmd {
            GnomeCommand::Handshake(payload) => {
                assert_eq!(payload.protocol_version, PROTOCOL_VERSION);
                let resp = GnomeResponse::Refused {
                    reason: format!("Incompatible protocol version. Expected {PROTOCOL_VERSION}"),
                    protocol_version: Some(2),
                };
                let resp_bytes = serde_json::to_vec(&resp).unwrap();
                write_frame(&mut server_sock, &resp_bytes).expect("write refused");
            }
            other => panic!("expected Handshake, got {other:?}"),
        }
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    let transport = UnixTransport::new(client_sock);

    let err = client.connect(transport, &verifier, 1000).unwrap_err();
    match err {
        GnomeIpcError::Fault(IpcFault::IncompatibleVersion { found, expected }) => {
            assert_eq!(found, PROTOCOL_VERSION);
            assert_eq!(expected, 2);
        }
        other => panic!("expected IncompatibleVersion, got {other:?}"),
    }
    assert!(!client.is_connected());
    server_thread.join().unwrap();
}

/// A refusal that names no protocol version is a plain refusal: its reason text is not parsed
/// for version hints.
#[test]
fn a_refusal_without_a_protocol_version_is_a_plain_handshake_refusal() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");

    let server_thread = thread::spawn(move || {
        read_frame(&mut server_sock).expect("read request");
        let resp = GnomeResponse::Refused {
            reason: format!("Incompatible protocol version. Expected {PROTOCOL_VERSION}"),
            protocol_version: None,
        };
        write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).expect("write refused");
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    let err = client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .unwrap_err();
    match err {
        GnomeIpcError::Fault(IpcFault::Serialization(message)) => {
            assert!(message.contains("handshake refused"), "{message}");
        }
        other => panic!("expected a plain handshake refusal, got {other:?}"),
    }
    assert!(!client.is_connected());
    server_thread.join().unwrap();
}

/// 3. Unauthorized peer UID is rejected before handshake
#[test]
fn unauthorized_peer_uid_is_rejected_before_handshake() {
    let (client_sock, _server_sock) = UnixStream::pair().expect("socketpair");
    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier {
        reported_uid: 1001, // Peer runs as UID 1001
    };
    let transport = UnixTransport::new(client_sock);

    // Caller expects UID 1000
    let err = client.connect(transport, &verifier, 1000).unwrap_err();
    match err {
        GnomeIpcError::UnauthorizedPeer {
            peer_uid,
            expected_uid,
        } => {
            assert_eq!(peer_uid, 1001);
            assert_eq!(expected_uid, 1000);
        }
        other => panic!("expected UnauthorizedPeer, got {other:?}"),
    }

    assert!(!client.is_connected());
}

/// 4. Payload > 1 MiB is rejected
#[test]
fn payload_exceeding_one_mib_is_rejected() {
    let (mut client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
    // Without the limits these calls would block on the socket: fail fast instead of hanging.
    let timeout = Some(std::time::Duration::from_secs(2));
    client_sock.set_read_timeout(timeout).unwrap();
    client_sock.set_write_timeout(timeout).unwrap();

    // Attempt writing a payload larger than 1 MiB
    let oversized = vec![b'a'; MAX_FRAME_BYTES + 1];
    let err = write_frame(&mut client_sock, &oversized).unwrap_err();
    match err {
        GnomeIpcError::Fault(IpcFault::FrameTooLarge { bytes, limit }) => {
            assert_eq!(bytes, MAX_FRAME_BYTES + 1);
            assert_eq!(limit, MAX_FRAME_BYTES);
        }
        other => panic!("expected FrameTooLarge, got {other:?}"),
    }

    // Attempt reading a header declaring length > 1 MiB
    let declared_length = (MAX_FRAME_BYTES as u32 + 500).to_be_bytes();
    server_sock.write_all(&declared_length).unwrap();
    let read_err = read_frame(&mut client_sock).unwrap_err();
    match read_err {
        GnomeIpcError::Fault(IpcFault::FrameTooLarge { bytes, limit }) => {
            assert_eq!(bytes, MAX_FRAME_BYTES + 500);
            assert_eq!(limit, MAX_FRAME_BYTES);
        }
        other => panic!("expected FrameTooLarge on read, got {other:?}"),
    }
}

/// 8. Lost health / disconnect suspends capabilities immediately
#[test]
fn lost_health_suspends_capabilities_immediately() {
    let (client_sock, server_sock) = UnixStream::pair().expect("socketpair");

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    let transport = UnixTransport::new(client_sock);

    // Drop server socket to simulate broken pipe / disconnect
    drop(server_sock);

    let _ = client.connect(transport, &verifier, 1000);
    assert!(!client.is_connected());

    // Client returns Unsupported
    let epoch = client.epoch();
    let res = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            epoch,
            OperationId::FIRST,
            WindowId::new(1),
            r(0, 0, 100, 100),
        )
    })
    .unwrap();
    assert_eq!(
        res,
        OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable
        }
    );
}

/// 8b. A peer that goes away between two frames (the extension disabled on a screen lock, a Shell
/// restart) ends the connection: neither the snapshot nor the probe keeps reporting it.
#[test]
fn a_peer_that_closes_between_frames_marks_the_client_disconnected() {
    let (client, server) = ScriptedPeer::echoing().connect(|peer, _| {
        read_frame(peer).expect("the snapshot request");
    });
    let adapter = GnomeWaylandAdapter::with_client(client);
    let driver = adapter.open(&adapter.probe()).expect("connected");

    let err = driver.snapshot().unwrap_err();
    server.join().unwrap();
    assert!(
        matches!(
            err,
            BackendError::UnavailableBackend {
                reason: UnavailableReason::IntegrationAbsent {
                    kind: tessera_backend::IntegrationKind::ShellExtension
                },
                ..
            }
        ),
        "{err:?}"
    );
    assert!(!adapter.client().lock().unwrap().is_connected());
    assert_eq!(
        adapter.probe().reason(),
        Some(&UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::ShellExtension
        })
    );
}

/// 8c. A send to a peer already gone fails with a broken pipe: an I/O error, not a serialization
/// one, and the client drops the dead connection.
#[test]
fn a_send_to_a_dead_peer_is_an_io_error_and_disconnects_the_client() {
    let (mut client, server) = ScriptedPeer::echoing().connect(|_, _| {});
    server.join().unwrap();
    let epoch = client.epoch();

    let err = submitted(&mut client, |t| {
        submit_focus(t, epoch, OperationId(1), WindowId::new(7))
    })
    .unwrap_err();
    assert!(matches!(err, GnomeIpcError::Io(_)), "{err:?}");
    assert!(!client.is_connected());
    assert_eq!(
        submitted(&mut client, |t| submit_focus(
            t,
            epoch,
            OperationId(2),
            WindowId::new(7)
        ))
        .unwrap(),
        OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable
        },
        "nothing is sent on a dropped connection"
    );
}

/// 8d. EOF in the middle of a payload leaves the stream out of step: an I/O error, and the client
/// drops the connection instead of reading what follows as a new frame.
#[test]
fn a_peer_that_closes_mid_frame_is_an_io_error_and_disconnects_the_client() {
    let (mut client, server) = ScriptedPeer::echoing().connect(|peer, _| {
        read_frame(peer).expect("the snapshot request");
        peer.write_all(&64u32.to_be_bytes()).unwrap();
        peer.write_all(b"{\"snapshot_page\"").unwrap(); // 16 of the 64 announced bytes
    });

    let err = client.fetch_snapshot().unwrap_err();
    server.join().unwrap();
    assert!(matches!(err, GnomeIpcError::Io(_)), "{err:?}");
    assert!(!client.is_connected());
}

fn connect_peer(client: &mut GnomeIpcClient) -> UnixStream {
    let (socket, mut peer) = UnixStream::pair().unwrap();
    let server = thread::spawn(move || {
        ack_handshake(&mut peer, None);
        peer
    });
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    client
        .connect(UnixTransport::new(socket), &verifier, 1000)
        .unwrap();
    server.join().unwrap()
}

#[test]
fn reconnect_binds_new_epoch_and_rejects_stale_epoch_replay() {
    use std::io::{ErrorKind, Read};

    let mut client = GnomeIpcClient::new();
    let first = connect_peer(&mut client);
    let initial_epoch = client.epoch();
    drop(first);
    client.disconnect();
    let mut replacement = connect_peer(&mut client);
    assert!(client.epoch() > initial_epoch);

    let stale_err = submitted(&mut client, |t| {
        submit_and_observe_geometry(
            t,
            initial_epoch,
            OperationId::FIRST,
            WindowId::new(1),
            r(0, 0, 100, 100),
        )
    })
    .unwrap_err();

    match stale_err {
        GnomeIpcError::Fault(IpcFault::StaleEpoch {
            command_epoch,
            active_epoch,
        }) => {
            assert_eq!(command_epoch, initial_epoch);
            assert_eq!(active_epoch, client.epoch());
        }
        other => panic!("expected StaleEpoch, got {other:?}"),
    }
    replacement.set_nonblocking(true).unwrap();
    assert_eq!(
        replacement.read(&mut [0]).unwrap_err().kind(),
        ErrorKind::WouldBlock
    );
}

/// Session epochs follow wall time while staying above the previous epoch on reconnect.
#[test]
fn session_epoch_advances_past_previous_epoch_and_tracks_wall_clock() {
    let mut client = GnomeIpcClient::new();
    let clock_before_first_connect = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system clock is after Unix epoch")
        .as_micros() as u64;
    let first = connect_peer(&mut client);
    let first_epoch = client.epoch();
    assert!(first_epoch >= clock_before_first_connect);
    drop(first);

    client.disconnect();
    let _second = connect_peer(&mut client);
    assert!(client.epoch() > first_epoch);
}

/// The acknowledged session epoch is the one snapshots and moves carry.
#[test]
fn handshake_session_epoch_is_used_for_snapshot_and_moves() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");

    let server_thread = thread::spawn(move || {
        let acked = ack_handshake(&mut server_sock, None);

        let req_bytes = read_frame(&mut server_sock).expect("read snapshot request");
        match GnomeCommand::from_frame(&req_bytes)
            .map(|(command, _)| command)
            .unwrap()
        {
            GnomeCommand::RequestSnapshotPage {
                epoch,
                page_index: 0,
                ..
            } => {
                assert_eq!(epoch, acked, "snapshot must use the acknowledged epoch");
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
            }
            other => panic!("expected page 0, got {other:?}"),
        }

        let req_bytes = read_frame(&mut server_sock).expect("read move");
        match GnomeCommand::from_frame(&req_bytes)
            .map(|(command, _)| command)
            .unwrap()
        {
            GnomeCommand::MoveResizeWindow {
                epoch,
                operation_id,
                ..
            } => {
                assert_eq!(epoch, acked, "moves must use the acknowledged epoch");
                let outcome = GnomeResponse::OperationOutcome(OperationReply::Applied {
                    operation_id,
                    observed_frame: Some(WireRect::new(0, 0, 100, 100)),
                    signal_monotonic_us: None,
                });
                write_frame(&mut server_sock, &serde_json::to_vec(&outcome).unwrap()).unwrap();
            }
            other => panic!("expected move, got {other:?}"),
        }
    });

    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .expect("connect");
    assert_ne!(client.epoch(), 0);

    let snapshot = client
        .fetch_snapshot()
        .expect("snapshot under the acknowledged epoch");
    assert_eq!(snapshot.windows.len(), 1);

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
    .expect("move under the acknowledged epoch");
    assert!(matches!(result, OperationResult::Applied { .. }));
    server_thread.join().unwrap();
}

/// An acknowledgement of any epoch but the one the client proposed is refused.
#[test]
fn handshake_ack_of_another_session_epoch_is_refused() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
    let server_thread = thread::spawn(move || ack_epoch(&mut server_sock, 1_700_000_000_000_000));
    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    let err = client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .expect_err("a foreign epoch is not adopted");
    assert!(matches!(
        err,
        GnomeIpcError::Fault(IpcFault::StaleEpoch { .. })
    ));
    server_thread.join().unwrap();
}
