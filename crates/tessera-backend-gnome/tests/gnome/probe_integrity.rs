// SPDX-License-Identifier: GPL-3.0-or-later
//! Probe results from announced operations and the extension integrity check.

use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tessera_backend_bridge::{
    submit_activate_workspace, submit_and_observe_geometry, submit_focus, submit_fullscreen,
    submit_maximize, submit_minimize, submit_move_to_workspace, submit_sticky,
};
use tessera_backend_gnome::doubles::transport::submitted;

use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::operation::{DiagnosticCode, OperationId, OperationResult};
use tessera_backend::registry::{BackendFactory, SessionDriver, UnavailableReason};
use tessera_core::WorkspaceId;
use tessera_core::layout::WindowId;

use crate::support::MockPeerVerifier;
use crate::support::scripted_peer::ScriptedPeer;
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::doubles::dto::rect as r;
use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::integrity::{
    ExtensionIntegrity, SHIPPED_EXTENSION_FILES, SHIPPED_EXTENSION_JS,
};
use tessera_backend_gnome::protocol::GnomeResponse;
use tessera_backend_gnome::session::GnomeSessionDriver;
use tessera_backend_gnome::transport::{UnixTransport, read_frame, write_frame};

/// Whether any frame followed the handshake; the thread waits 300 ms for one.
fn frame_follows_handshake(peer: &mut UnixStream, _epoch: u64) -> bool {
    peer.set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    read_frame(peer).is_ok()
}

/// An operation the peer did not announce is Unsupported and never sent.
#[test]
fn gnome_probe_honors_the_announced_operations_and_never_attempts_the_rest() {
    let (client, server) = ScriptedPeer::announcing(vec!["window_enumerate".to_owned()])
        .connect(frame_follows_handshake);
    let adapter = GnomeWaylandAdapter::with_client(client);

    let probe = adapter.probe();
    assert!(probe.is_available());
    assert_eq!(
        probe.operations(),
        OperationSet::from_slice(&[BackendOperation::WindowEnumerate])
    );

    let result = {
        let client = adapter.client();
        let mut client = client.lock().unwrap();
        let epoch = client.epoch();
        submitted(&mut client, |t| {
            submit_and_observe_geometry(
                t,
                epoch,
                OperationId::FIRST,
                WindowId::new(10),
                r(0, 0, 100, 100),
            )
        })
        .expect("a result, not an error")
    };
    assert_eq!(
        result,
        OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable
        }
    );
    assert!(!server.join().unwrap(), "no command reached the peer");
}

/// What the extension announces and what the opened session exposes are the same set: a facet
/// missing for an announced operation, or one handed out for an operation not announced, fails.
#[test]
fn the_announced_operations_are_exactly_the_exposed_facets() {
    use tessera_backend_test_support::contract::factory_declaration_mismatches;

    let every: Vec<BackendOperation> = BackendOperation::ALL.to_vec();
    // The workspace read, the geometry request and the maximize handle are one facet each for two
    // operations, so each pair is announced together.
    let pairs = [
        [
            BackendOperation::WorkspaceEnumerate,
            BackendOperation::WorkspaceObserve,
        ],
        [BackendOperation::WindowMove, BackendOperation::WindowResize],
        [
            BackendOperation::WindowMaximize,
            BackendOperation::WindowUnmaximize,
        ],
    ];
    let mut announcements: Vec<Vec<BackendOperation>> = vec![every.clone()];
    announcements.extend(pairs.iter().map(|pair| pair.to_vec()));
    announcements.extend(
        every
            .iter()
            .filter(|operation| !pairs.iter().any(|pair| pair.contains(operation)))
            .map(|operation| vec![*operation]),
    );
    for announced in announcements {
        let names = announced.iter().map(|op| op.as_str().to_owned()).collect();
        let (client, server) = ScriptedPeer::announcing(names).connect(frame_follows_handshake);
        let adapter = GnomeWaylandAdapter::with_client(client);
        assert_eq!(
            factory_declaration_mismatches(&adapter).expect("the announcing peer opens"),
            Vec::<String>::new(),
            "announced {announced:?}"
        );
        server.join().unwrap();
    }
}

/// A client whose handshake the peer answered with protocol 99.
fn client_refused_for_version() -> GnomeIpcClient {
    let mut client = GnomeIpcClient::new();
    let (connected, server) =
        ScriptedPeer::answering(|ack| ack.protocol_version = 99).dial(&mut client, |_, _| {});
    connected.expect_err("version refused");
    server.join().unwrap();
    client
}

/// Probe: an incompatible peer is told apart from an absent one.
#[test]
fn gnome_probe_reports_an_incompatible_extension_not_an_absent_one() {
    let adapter = GnomeWaylandAdapter::with_client(client_refused_for_version());
    assert!(matches!(
        adapter.probe().reason(),
        Some(UnavailableReason::IntegrationIncompatible { kind: tessera_backend::IntegrationKind::ShellExtension, detail }) if detail.contains("99")
    ));
}

/// Probe: a `Hello` the extension refuses is reported with its reason, not as an absent extension.
#[test]
fn gnome_probe_reports_a_refused_hello_not_an_absent_extension() {
    let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
    let server = thread::spawn(move || {
        read_frame(&mut server_sock).expect("read handshake");
        let resp = GnomeResponse::Refused {
            reason: "caller not allowed".to_string(),
            protocol_version: None,
        };
        write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap()).expect("write refusal");
    });
    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1000 };
    client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .expect_err("refused");
    server.join().unwrap();
    let adapter = GnomeWaylandAdapter::with_client(client);
    assert!(matches!(
        adapter.probe().reason(),
        Some(UnavailableReason::IntegrationIncompatible { kind: tessera_backend::IntegrationKind::ShellExtension, detail }) if detail == "caller not allowed"
    ));
}

/// Probe: an extension that refuses this process as controller (slot taken, or this executable is
/// not one it admits) reports that refusal by name, not as an incompatible extension.
#[test]
fn gnome_probe_reports_a_refused_controller_as_a_refused_peer() {
    for reason in [
        tessera_backend_gnome::protocol::REASON_CONTROLLER_BUSY,
        tessera_backend_gnome::protocol::REASON_FOREIGN_PEER,
    ] {
        let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
        let server = thread::spawn(move || {
            read_frame(&mut server_sock).expect("read handshake");
            let resp = GnomeResponse::Refused {
                reason: reason.to_string(),
                protocol_version: None,
            };
            write_frame(&mut server_sock, &serde_json::to_vec(&resp).unwrap())
                .expect("write refusal");
        });
        let mut client = GnomeIpcClient::new();
        let verifier = MockPeerVerifier { reported_uid: 1000 };
        client
            .connect(UnixTransport::new(client_sock), &verifier, 1000)
            .expect_err("refused");
        server.join().unwrap();
        let adapter = GnomeWaylandAdapter::with_client(client);
        assert!(
            matches!(
                adapter.probe().reason(),
                Some(UnavailableReason::PeerRefused { kind: tessera_backend::IntegrationKind::ShellExtension, detail }) if detail == reason
            ),
            "{reason}"
        );
    }
}

/// Probe: a peer of another UID is unverified, not absent.
#[test]
fn gnome_probe_reports_an_unauthorized_peer_as_unverified() {
    let (client_sock, _server_sock) = UnixStream::pair().expect("socketpair");
    let mut client = GnomeIpcClient::new();
    let verifier = MockPeerVerifier { reported_uid: 1001 };
    client
        .connect(UnixTransport::new(client_sock), &verifier, 1000)
        .expect_err("unauthorized");
    let adapter = GnomeWaylandAdapter::with_client(client);
    assert!(matches!(
        adapter.probe().reason(),
        Some(UnavailableReason::PeerUnverified {
            kind: tessera_backend::IntegrationKind::ShellExtension,
            ..
        })
    ));
}

/// The installed `extension.js` path inside a fresh temp dir. Given `contents`, it holds them as the entry
/// point beside every other shipped file (the modules and the metadata), so only the entry point can differ.
fn installed_copy(contents: Option<&[u8]>) -> (tempfile::TempDir, ExtensionIntegrity) {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("extension.js");
    if let Some(bytes) = contents {
        for file in &SHIPPED_EXTENSION_FILES {
            std::fs::write(dir.path().join(file.name), file.bytes).expect("write");
        }
        std::fs::write(&path, bytes).expect("write");
    }
    (dir, ExtensionIntegrity::new(path, SHIPPED_EXTENSION_JS))
}

/// An update of Tessera leaves the installed extension in place: while it is connected it keeps
/// its operations, and the difference is reported.
#[test]
fn a_drifted_installed_extension_keeps_its_operations_while_it_is_connected() {
    let mut drifted = SHIPPED_EXTENSION_JS.to_vec();
    *drifted.last_mut().unwrap() ^= 1;
    let (_dir, integrity) = installed_copy(Some(&drifted));
    let (client, server) = ScriptedPeer::announcing(vec!["window_enumerate".to_owned()])
        .connect(frame_follows_handshake);
    let adapter = GnomeWaylandAdapter::with_client(client).with_integrity(integrity);
    let probe = adapter.probe();
    assert!(probe.is_available(), "drift degrades, it does not refuse");
    assert_eq!(
        probe.degraded_operations(),
        [(BackendOperation::WindowEnumerate, DRIFTED)]
    );
    drop(adapter);
    server.join().unwrap();
}

const DRIFTED: tessera_backend::DegradedReason =
    tessera_backend::DegradedReason::IntegrationDrifted {
        kind: tessera_backend::IntegrationKind::ShellExtension,
    };

#[test]
fn gnome_probe_accepts_an_identical_installed_extension() {
    let (_dir, integrity) = installed_copy(Some(SHIPPED_EXTENSION_JS));
    let (client, server) = ScriptedPeer::announcing(vec!["window_enumerate".to_owned()])
        .connect(frame_follows_handshake);
    let adapter = GnomeWaylandAdapter::with_client(client).with_integrity(integrity);
    let probe = adapter.probe();
    assert!(probe.is_available());
    assert_eq!(probe.degraded_operations(), []);
    drop(adapter);
    server.join().unwrap();
}

/// Connected but nothing to compare against: unverified. Not connected and no file: absent.
#[test]
fn gnome_probe_distinguishes_a_missing_installed_file_by_connection() {
    let (_dir, integrity) = installed_copy(None);
    let (client, server) = ScriptedPeer::announcing(vec!["window_enumerate".to_owned()])
        .connect(frame_follows_handshake);
    let connected = GnomeWaylandAdapter::with_client(client).with_integrity(integrity.clone());
    assert!(matches!(
        connected.probe().reason(),
        Some(UnavailableReason::ExtensionIntegrity(
            tessera_backend::registry::ExtensionIntegrityFault::Missing { .. }
        ))
    ));
    drop(connected);
    server.join().unwrap();

    let absent = GnomeWaylandAdapter::new().with_integrity(integrity);
    assert_eq!(
        absent.probe().reason(),
        Some(&UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::ShellExtension
        })
    );
}

/// A drifted file is reported even while the extension is disconnected (e.g. disabled).
#[test]
fn gnome_probe_reports_drift_while_disconnected() {
    let (_dir, integrity) = installed_copy(Some(b"tampered"));
    let adapter = GnomeWaylandAdapter::new().with_integrity(integrity);
    assert!(matches!(
        adapter.probe().reason(),
        Some(UnavailableReason::ExtensionIntegrity(
            tessera_backend::registry::ExtensionIntegrityFault::Drifted { .. }
        ))
    ));
}

/// `--debug-info` opens a read-only session even with the extension absent;
/// it exposes no inspection facet, so the inventory is reported unsupported, not empty.
#[test]
fn open_inspection_succeeds_without_the_extension_and_offers_no_inventory() {
    let adapter = GnomeWaylandAdapter::new();
    assert!(!adapter.probe().is_available());
    let driver = adapter.open_inspection().expect("a read-only session");
    assert!(driver.inspection().is_none());
}
/// Every operation omitted from an otherwise complete announcement is not advertised and
/// its dispatch is refused as Unsupported without a frame reaching the peer.
#[test]
fn gnome_omitting_any_single_operation_makes_its_dispatch_unsupported() {
    fn refused<T>(result: Result<OperationResult<T>, GnomeIpcError>) -> bool {
        matches!(
            result,
            Ok(OperationResult::Unsupported {
                reason: DiagnosticCode::CapabilityUnavailable
            })
        )
    }
    let (w, ws) = (WindowId::new(7), WorkspaceId::new(2));
    let mut peers = Vec::new();
    for omitted in BackendOperation::ALL {
        let names = BackendOperation::ALL
            .into_iter()
            .filter(|op| *op != omitted)
            .map(|op| op.as_str().to_owned())
            .collect();
        let (mut client, server) = ScriptedPeer::announcing(names).connect(frame_follows_handshake);
        assert!(
            !client.announced_operations().contains(omitted),
            "{omitted:?} still advertised"
        );
        let (epoch, id) = (client.epoch(), OperationId::FIRST);
        // `None`: the adapter has no dispatch for this operation, so only the advertising is checked.
        let dispatched = match omitted {
            BackendOperation::WindowMove | BackendOperation::WindowResize => {
                Some(refused(submitted(&mut client, |t| {
                    submit_and_observe_geometry(t, epoch, id, w, r(0, 0, 100, 100))
                })))
            }
            BackendOperation::WindowFocusRequest => Some(refused(submitted(&mut client, |t| {
                submit_focus(t, epoch, id, w)
            }))),
            BackendOperation::WorkspaceActivate => Some(refused(submitted(&mut client, |t| {
                submit_activate_workspace(t, epoch, id, ws)
            }))),
            BackendOperation::WindowWorkspaceMove => Some(refused(submitted(&mut client, |t| {
                submit_move_to_workspace(t, epoch, id, w, ws)
            }))),
            BackendOperation::WindowSticky => Some(refused(submitted(&mut client, |t| {
                submit_sticky(t, epoch, id, w, true)
            }))),
            BackendOperation::WindowMaximize => Some(refused(submitted(&mut client, |t| {
                submit_maximize(t, epoch, id, w, true)
            }))),
            BackendOperation::WindowUnmaximize => Some(refused(submitted(&mut client, |t| {
                submit_maximize(t, epoch, id, w, false)
            }))),
            BackendOperation::WindowMinimize => Some(refused(submitted(&mut client, |t| {
                submit_minimize(t, epoch, id, w)
            }))),
            BackendOperation::WindowFullscreen => Some(refused(submitted(&mut client, |t| {
                submit_fullscreen(t, epoch, id, w, true)
            }))),
            BackendOperation::WindowEnumerate
            | BackendOperation::WindowObserve
            | BackendOperation::WindowGeometryRead
            | BackendOperation::WindowFocusRead
            | BackendOperation::WorkspaceEnumerate
            | BackendOperation::WorkspaceObserve
            | BackendOperation::OutputEnumerate
            | BackendOperation::OutputGeometryRead
            | BackendOperation::OutputObserve
            | BackendOperation::GlobalHotkeyRegister
            | BackendOperation::GlobalHotkeyUnregister
            | BackendOperation::DecorationRead
            | BackendOperation::DecorationSet
            | BackendOperation::WindowPick
            | BackendOperation::WindowAbove
            | BackendOperation::WindowBackground
            | BackendOperation::WindowInspect
            | BackendOperation::PointerRead
            | BackendOperation::WindowSizeLimitsRead => None,
        };
        if let Some(dispatched) = dispatched {
            assert!(dispatched, "{omitted:?} was dispatched although omitted");
        }
        peers.push((omitted, server));
    }
    for (omitted, server) in peers {
        assert!(
            !server.join().unwrap(),
            "{omitted:?}: a command reached the peer"
        );
    }
}

#[test]
fn gnome_probe_reports_the_tiling_set_when_the_peer_announces_it() {
    let names = BackendOperation::TILING_REQUIRED
        .iter()
        .map(|op| op.as_str().to_owned())
        .collect();
    let (client, server) = ScriptedPeer::announcing(names).connect(frame_follows_handshake);
    let adapter = GnomeWaylandAdapter::with_client(client);
    assert_eq!(
        adapter.probe().operations(),
        OperationSet::tiling_required()
    );
    server.join().unwrap();
}

#[test]
fn gnome_session_driver_conditions_facets_on_announced_operations() {
    // 1. Peer with no facet-backed operation announced
    let (client, server) = ScriptedPeer::announcing(vec!["window_enumerate".to_owned()])
        .connect(frame_follows_handshake);
    let driver = GnomeSessionDriver::new(Arc::new(Mutex::new(client)));
    assert!(driver.geometry_request().is_none());
    assert!(driver.window_focus_request().is_none());
    assert!(driver.workspace_activation().is_none());
    assert!(driver.window_workspace_move().is_none());
    assert!(driver.window_sticky().is_none());
    assert!(driver.window_maximize().is_none());
    assert!(driver.window_minimize().is_none());
    assert!(driver.window_fullscreen().is_none());
    assert!(driver.output_enumeration().is_none());
    assert!(driver.output_geometry().is_none());
    server.join().unwrap();

    // 2. Peer with selective operations announced: output_enumerate without output_geometry_read
    let (client, server) = ScriptedPeer::announcing(vec![
        "window_move".to_owned(),
        "window_maximize".to_owned(),
        "output_enumerate".to_owned(),
    ])
    .connect(frame_follows_handshake);
    let driver = GnomeSessionDriver::new(Arc::new(Mutex::new(client)));
    assert!(driver.geometry_request().is_some());
    assert!(driver.window_maximize().is_some());
    assert!(driver.output_enumeration().is_some());
    assert!(driver.window_focus_request().is_none());
    assert!(driver.workspace_activation().is_none());
    assert!(driver.window_workspace_move().is_none());
    assert!(driver.window_sticky().is_none());
    assert!(driver.window_minimize().is_none());
    assert!(driver.window_fullscreen().is_none());
    assert!(driver.output_geometry().is_none());
    server.join().unwrap();

    // 3. Peer with all operations announced
    let (client, server) = ScriptedPeer::announcing(vec![
        "window_move".to_owned(),
        "window_focus_request".to_owned(),
        "workspace_activate".to_owned(),
        "window_workspace_move".to_owned(),
        "window_sticky".to_owned(),
        "window_maximize".to_owned(),
        "window_minimize".to_owned(),
        "window_fullscreen".to_owned(),
        "output_enumerate".to_owned(),
        "output_geometry_read".to_owned(),
    ])
    .connect(frame_follows_handshake);
    let driver = GnomeSessionDriver::new(Arc::new(Mutex::new(client)));
    assert!(driver.geometry_request().is_some());
    assert!(driver.window_focus_request().is_some());
    assert!(driver.workspace_activation().is_some());
    assert!(driver.window_workspace_move().is_some());
    assert!(driver.window_sticky().is_some());
    assert!(driver.window_maximize().is_some());
    assert!(driver.window_minimize().is_some());
    assert!(driver.window_fullscreen().is_some());
    assert!(driver.output_enumeration().is_some());
    assert!(driver.output_geometry().is_some());
    server.join().unwrap();
}
