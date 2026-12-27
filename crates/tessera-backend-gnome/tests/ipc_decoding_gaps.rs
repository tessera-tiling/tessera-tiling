// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Behavioral contracts of the GNOME IPC decoding and handshake that a mutation review found
//! unpinned: version comparison, refusal reporting, snapshot bounds and defaults, and the
//! desktop/session classification of the adapter.

use crate::support;
use tessera_backend::IpcFault;
use tessera_backend_bridge::submit_and_observe_geometry;
use tessera_backend_gnome::doubles::transport::submitted;

use std::os::unix::net::UnixStream;
use std::thread::{self, JoinHandle};

use support::MockPeerVerifier;
use tessera_backend::operation::OperationId;
use tessera_backend::registry::{BackendFactory, SessionFacts};
use tessera_backend_bridge::{MAX_SNAPSHOT_PAGES, MAX_WINDOWS_PER_PAGE};
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::doubles::dto::{output_dto, window_dto};
use tessera_backend_gnome::doubles::peer::{ack_handshake, receive, send};
use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::protocol::{
    EXTENSION_UUID, GnomeCommand, GnomeResponse, GnomeSnapshotPage, GnomeWindowDto,
    HandshakePayload, OperationReply, PROTOCOL_VERSION, REASON_CONTROLLER_BUSY,
};
use tessera_backend_gnome::transport::{UnixTransport, read_frame, write_frame};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::observed::{Unobserved, WindowMembership};

fn window(id: u64, workspace: Option<u32>, output: Option<&str>) -> GnomeWindowDto {
    GnomeWindowDto {
        workspace,
        output: output.map(str::to_owned),
        ..window_dto(id)
    }
}

fn page(
    epoch: u64,
    page_index: usize,
    total_pages: usize,
    windows: Vec<GnomeWindowDto>,
) -> GnomeSnapshotPage {
    GnomeSnapshotPage {
        epoch,
        page_index,
        total_pages,
        windows,
        outputs: vec![output_dto("DP-1")],
        active_workspace: 1,
        workspaces_count: 3,
        workspace_keys: Vec::new(),
        focused_window: None,
    }
}

fn pair() -> (UnixStream, UnixStream) {
    UnixStream::pair().expect("socketpair")
}

fn connected(client_sock: UnixStream) -> GnomeIpcClient {
    let mut client = GnomeIpcClient::new();
    client
        .connect(
            UnixTransport::new(client_sock),
            &MockPeerVerifier { reported_uid: 1000 },
            1000,
        )
        .expect("connect");
    client
}

/// Serves a handshake, then one snapshot page per entry of `pages(epoch)` as it is asked.
fn serve_pages(
    mut sock: UnixStream,
    pages: impl FnOnce(u64) -> Vec<GnomeSnapshotPage> + Send + 'static,
) -> JoinHandle<()> {
    thread::spawn(move || {
        let epoch = ack_handshake(&mut sock, None);
        for page in pages(epoch) {
            match receive(&mut sock) {
                GnomeCommand::RequestSnapshotPage { page_index, .. } => {
                    assert_eq!(page_index, page.page_index);
                    send(&mut sock, &GnomeResponse::SnapshotPage(page));
                }
                other => panic!("expected a page request, got {other:?}"),
            }
        }
    })
}

#[test]
fn an_extension_that_acks_an_older_protocol_than_ours_is_incompatible() {
    let (client_sock, mut server_sock) = pair();
    let server = thread::spawn(move || {
        let epoch = match receive(&mut server_sock) {
            GnomeCommand::Handshake(p) => p.session_epoch,
            other => panic!("expected Handshake, got {other:?}"),
        };
        send(
            &mut server_sock,
            &GnomeResponse::HandshakeAck(HandshakePayload {
                protocol_version: PROTOCOL_VERSION - 1,
                extension_uuid: EXTENSION_UUID.to_owned(),
                session_epoch: epoch,
                session_token: Some("t".to_owned()),
                role: None,
                supported_operations: vec!["window_enumerate".to_owned()],
            }),
        );
    });
    let mut client = GnomeIpcClient::new();
    let err = client
        .connect(
            UnixTransport::new(client_sock),
            &MockPeerVerifier { reported_uid: 1000 },
            1000,
        )
        .unwrap_err();
    assert_eq!(
        err,
        GnomeIpcError::Fault(IpcFault::IncompatibleVersion {
            found: PROTOCOL_VERSION - 1,
            expected: PROTOCOL_VERSION,
        })
    );
    assert!(!client.is_connected());
    server.join().unwrap();
}

#[test]
fn a_refusal_naming_another_version_reports_ours_as_found_and_theirs_as_expected() {
    let (client_sock, mut server_sock) = pair();
    let expected = PROTOCOL_VERSION + 1;
    let server = thread::spawn(move || {
        receive(&mut server_sock);
        send(
            &mut server_sock,
            &GnomeResponse::Refused {
                reason: "wrong protocol".to_owned(),
                protocol_version: Some(expected),
            },
        );
    });
    let mut client = GnomeIpcClient::new();
    let err = client
        .connect(
            UnixTransport::new(client_sock),
            &MockPeerVerifier { reported_uid: 1000 },
            1000,
        )
        .unwrap_err();
    assert_eq!(
        err,
        GnomeIpcError::Fault(IpcFault::IncompatibleVersion {
            found: PROTOCOL_VERSION,
            expected,
        })
    );
    server.join().unwrap();
}

/// The token the extension issued in its ack goes with every later request
/// (never with the hello), and a snapshot asks for titles only while the client wants them.
#[test]
fn every_request_after_the_handshake_carries_the_acked_token_and_says_whether_titles_are_wanted() {
    let (client_sock, mut server_sock) = pair();
    let server = thread::spawn(move || {
        let (hello, token) =
            GnomeCommand::from_frame(&read_frame(&mut server_sock).unwrap()).expect("a hello");
        assert_eq!(token, None, "the hello carries no token");
        let GnomeCommand::Handshake(hello) = hello else {
            panic!("expected Handshake, got {hello:?}");
        };
        assert_eq!(
            hello.session_token, None,
            "the client never proposes a token"
        );
        let epoch = hello.session_epoch;
        send(
            &mut server_sock,
            &GnomeResponse::HandshakeAck(HandshakePayload {
                session_token: Some("5e55107".to_owned()),
                role: None,
                ..hello
            }),
        );
        let mut asked = Vec::new();
        for _ in 0..1 {
            let (request, token) =
                GnomeCommand::from_frame(&read_frame(&mut server_sock).unwrap()).unwrap();
            assert_eq!(token.as_deref(), Some("5e55107"));
            let GnomeCommand::RequestSnapshotPage { include_titles, .. } = request else {
                panic!("expected a page request, got {request:?}");
            };
            asked.push(include_titles);
            send(
                &mut server_sock,
                &GnomeResponse::SnapshotPage(page(epoch, 0, 1, vec![])),
            );
        }
        asked
    });
    let mut client = connected(client_sock);
    client.fetch_snapshot().expect("snapshot");
    assert_eq!(server.join().unwrap(), vec![true]);
}

/// An ack without a token is an extension that cannot bind the session: the client refuses it
/// rather than talking to it unauthenticated.
#[test]
fn an_ack_without_a_session_token_is_refused_and_leaves_the_client_disconnected() {
    let (client_sock, mut server_sock) = pair();
    let server = thread::spawn(move || {
        let GnomeCommand::Handshake(hello) = receive(&mut server_sock) else {
            panic!("expected Handshake");
        };
        send(&mut server_sock, &GnomeResponse::HandshakeAck(hello));
    });
    let mut client = GnomeIpcClient::new();
    let err = client
        .connect(
            UnixTransport::new(client_sock),
            &MockPeerVerifier { reported_uid: 1000 },
            1000,
        )
        .unwrap_err();
    assert_eq!(err, GnomeIpcError::MissingSessionToken);
    assert!(!client.is_connected());
    server.join().unwrap();
}

/// A second controller is refused by name: the client reports `ControllerBusy` and keeps the
/// extension's words for the probe.
#[test]
fn a_refusal_because_another_controller_holds_the_slot_is_controller_busy() {
    let (client_sock, mut server_sock) = pair();
    let server = thread::spawn(move || {
        receive(&mut server_sock);
        send(
            &mut server_sock,
            &GnomeResponse::Refused {
                reason: REASON_CONTROLLER_BUSY.to_owned(),
                protocol_version: None,
            },
        );
    });
    let mut client = GnomeIpcClient::new();
    let err = client
        .connect(
            UnixTransport::new(client_sock),
            &MockPeerVerifier { reported_uid: 1000 },
            1000,
        )
        .unwrap_err();
    assert_eq!(err, GnomeIpcError::ControllerBusy);
    assert_eq!(client.last_refused_hello(), Some(REASON_CONTROLLER_BUSY));
    assert!(!client.is_connected());
    server.join().unwrap();
}

#[test]
fn a_refused_read_is_refused_not_malformed() {
    let (client_sock, mut server_sock) = pair();
    let server = thread::spawn(move || {
        ack_handshake(&mut server_sock, None);
        receive(&mut server_sock);
        send(
            &mut server_sock,
            &GnomeResponse::Refused {
                reason: "no reads for you".to_owned(),
                protocol_version: None,
            },
        );
    });
    let mut client = connected(client_sock);
    let err = client.fetch_workspaces().unwrap_err();
    assert_eq!(err, GnomeIpcError::Refused("no reads for you".to_owned()));
    server.join().unwrap();
}

#[test]
fn a_page_of_exactly_the_window_limit_is_accepted() {
    let (client_sock, server_sock) = pair();
    let server = serve_pages(server_sock, |epoch| {
        let windows = (0..MAX_WINDOWS_PER_PAGE as u64)
            .map(|id| window(id, Some(1), None))
            .collect();
        vec![page(epoch, 0, 1, windows)]
    });
    let mut client = connected(client_sock);
    let snapshot = client
        .fetch_snapshot()
        .expect("the limit itself is allowed");
    assert_eq!(snapshot.windows.len(), MAX_WINDOWS_PER_PAGE);
    server.join().unwrap();
}

#[test]
fn a_walk_of_exactly_the_page_limit_is_read_whole() {
    let (client_sock, server_sock) = pair();
    let server = serve_pages(server_sock, |epoch| {
        (0..MAX_SNAPSHOT_PAGES)
            .map(|index| {
                page(
                    epoch,
                    index,
                    MAX_SNAPSHOT_PAGES,
                    vec![window(index as u64, Some(1), None)],
                )
            })
            .collect()
    });
    let mut client = connected(client_sock);
    let snapshot = client
        .fetch_snapshot()
        .expect("the limit itself is allowed");
    assert_eq!(snapshot.windows.len(), MAX_SNAPSHOT_PAGES);
    server.join().unwrap();
}

#[test]
fn a_snapshot_with_unknown_output_identity_is_a_protocol_error() {
    let (client_sock, mut server_sock) = pair();
    let server = thread::spawn(move || {
        let epoch = ack_handshake(&mut server_sock, None);
        match receive(&mut server_sock) {
            GnomeCommand::RequestSnapshotPage { page_index: 0, .. } => {}
            other => panic!("expected page 0 request, got {other:?}"),
        }
        let mut response = serde_json::to_value(GnomeResponse::SnapshotPage(page(
            epoch,
            0,
            1,
            vec![window(7, Some(1), None)],
        )))
        .expect("serialize page");
        response["payload"]["outputs"][0]["connector"] = serde_json::Value::Null;
        write_frame(
            &mut server_sock,
            &serde_json::to_vec(&response).expect("serialize malformed response"),
        )
        .expect("write malformed response");
    });
    let mut client = connected(client_sock);
    assert!(matches!(
        client.fetch_snapshot(),
        Err(GnomeIpcError::Fault(IpcFault::Serialization(_)))
    ));
    server.join().unwrap();
}

#[test]
fn a_window_without_a_workspace_has_unknown_membership_and_the_snapshot_continues() {
    let (client_sock, server_sock) = pair();
    let server = serve_pages(server_sock, |epoch| {
        vec![page(epoch, 0, 1, vec![window(7, None, None)])]
    });
    let mut client = connected(client_sock);
    let snapshot = client.fetch_snapshot().expect("snapshot continues");
    assert_eq!(
        snapshot.windows[0].membership,
        WindowMembership::Unknown(Unobserved::Unread)
    );
    server.join().unwrap();
}

#[test]
fn a_snapshot_with_zero_workspaces_is_a_protocol_error() {
    let (client_sock, server_sock) = pair();
    let server = serve_pages(server_sock, |epoch| {
        let mut first = page(epoch, 0, 1, vec![window(7, Some(1), None)]);
        first.workspaces_count = 0;
        vec![first]
    });
    let mut client = connected(client_sock);
    assert!(matches!(
        client.fetch_snapshot(),
        Err(GnomeIpcError::Fault(IpcFault::Serialization(_)))
    ));
    server.join().unwrap();
}

#[test]
fn a_valid_snapshot_workspace_is_accepted() {
    let (client_sock, server_sock) = pair();
    let server = serve_pages(server_sock, |epoch| {
        vec![page(epoch, 0, 1, vec![window(7, Some(2), None)])]
    });
    let mut client = connected(client_sock);
    let snapshot = client.fetch_snapshot().expect("valid workspace data");
    assert_eq!(snapshot.windows[0].membership, WorkspaceId::new(2).into());
    assert_eq!(snapshot.workspaces.len(), 3);
    server.join().unwrap();
}

#[test]
fn a_clean_snapshot_after_a_failed_one_lowers_the_mutation_gate() {
    let (client_sock, mut server_sock) = pair();
    let target = Rect::new(10, 10, 300, 200).expect("a rectangle");
    let server = thread::spawn(move || {
        let epoch = ack_handshake(&mut server_sock, None);
        // First walk: no usable output, so the snapshot fails and gates mutations.
        receive(&mut server_sock);
        let mut empty = page(epoch, 0, 1, vec![]);
        empty.outputs.clear();
        send(&mut server_sock, &GnomeResponse::SnapshotPage(empty));
        // Second walk: clean.
        receive(&mut server_sock);
        send(
            &mut server_sock,
            &GnomeResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7, Some(1), None)])),
        );
        match receive(&mut server_sock) {
            GnomeCommand::MoveResizeWindow {
                operation_id,
                frame,
                ..
            } => send(
                &mut server_sock,
                &GnomeResponse::OperationOutcome(OperationReply::Applied {
                    operation_id,
                    observed_frame: Some(frame),
                    signal_monotonic_us: None,
                }),
            ),
            other => panic!("the move never reached the extension: {other:?}"),
        }
    });
    let mut client = connected(client_sock);
    assert_eq!(
        client.fetch_snapshot().unwrap_err(),
        GnomeIpcError::NoValidMonitor
    );
    client.fetch_snapshot().expect("a clean snapshot");
    let epoch = client.epoch();
    let result = submitted(&mut client, |t| {
        submit_and_observe_geometry(t, epoch, OperationId::FIRST, WindowId::new(7), target)
    })
    .expect("not gated after a clean snapshot");
    assert!(result.is_applied(), "{result:?}");
    server.join().unwrap();
}

#[test]
fn the_adapter_serves_only_a_gnome_wayland_session() {
    let adapter = GnomeWaylandAdapter::new();
    let serves = |desktop, session_type| {
        adapter.serves(
            &SessionFacts::default()
                .with_desktop(desktop)
                .with_session_type(session_type),
        )
    };
    assert!(serves(Some("GNOME"), Some("wayland")));
    // `XDG_CURRENT_DESKTOP` is a colon-separated list; the match is per entry and case-blind.
    assert!(serves(Some("ubuntu:GNOME"), Some("Wayland")));
    assert!(serves(Some("gnome"), Some("wayland")));
    assert!(!serves(Some("GNOME"), Some("x11")));
    assert!(!serves(Some("KDE"), Some("wayland")));
    assert!(!serves(Some("GNOME"), None));
    assert!(!serves(None, Some("wayland")));
    assert!(!serves(Some("GNOME-Classic-X"), Some("wayland")));
}
