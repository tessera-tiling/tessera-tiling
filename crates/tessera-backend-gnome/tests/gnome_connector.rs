// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Connector and reconnect tests for the GNOME client, against a fake extension serving a real
//! unix socket in a private temporary directory.

use crate::support;

use std::os::unix::net::UnixListener;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use support::MockPeerVerifier;
use tessera_backend::registry::BackendFactory;
use tessera_backend_bridge::IpcFault;
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::connector::{ConnectorState, GnomeConnector};
use tessera_backend_gnome::doubles::fake_shell::{Dir, bind, one_window_page};
use tessera_backend_gnome::doubles::peer::ack_hello;
use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::protocol::GnomeEvent;
use tessera_backend_gnome::transport::{read_frame, write_frame};
use tessera_backend_test_support::contract::monitors::{monitor_cases, write_kernel_ports};

const UID: u32 = 1000;

/// Serves one connection per entry of `connections`, echoing each core-selected epoch and then
/// (when `snapshot`) one snapshot page of a single window.
fn serve(listener: UnixListener, connections: Vec<u64>, snapshot: bool) -> JoinHandle<()> {
    thread::spawn(move || {
        for _ in connections {
            let (mut stream, _) = listener.accept().unwrap();
            let epoch = ack_hello(&mut stream);
            if snapshot {
                read_frame(&mut stream).unwrap();
                let page = one_window_page(epoch, 10);
                write_frame(&mut stream, &serde_json::to_vec(&page).unwrap()).unwrap();
            }
        }
    })
}

fn connector(dir: &Dir) -> GnomeConnector {
    GnomeConnector::new(dir.socket(), UID)
}

const VERIFIER: MockPeerVerifier = MockPeerVerifier { reported_uid: UID };

#[test]
fn connecting_resnapshots_and_reports_the_acknowledged_epoch() {
    let dir = Dir::new("connector");
    let server = serve(bind(&dir, 0o600), vec![7], true);
    let mut client = GnomeIpcClient::new();
    let state = connector(&dir).connect(&mut client, &VERIFIER);
    let ConnectorState::Connected { epoch, snapshot } = state else {
        panic!("expected Connected, got {state:?}");
    };
    assert!(epoch > 0);
    assert_eq!(snapshot.windows.len(), 1);
    assert!(client.is_connected());
    server.join().unwrap();
}

#[test]
fn a_socket_open_to_group_or_others_is_refused_without_retry() {
    let dir = Dir::new("connector");
    let _listener = bind(&dir, 0o660);
    let mut client = GnomeIpcClient::new();
    let state = connector(&dir).connect(&mut client, &VERIFIER);
    assert!(
        matches!(
            state,
            ConnectorState::Unavailable {
                last_error: GnomeIpcError::InsecureSocket { mode: 0o660 },
            }
        ),
        "{state:?}"
    );
    assert!(!client.is_connected());
}

#[test]
fn a_peer_of_another_uid_is_refused_without_retry() {
    let dir = Dir::new("connector");
    let _listener = bind(&dir, 0o600);
    let mut client = GnomeIpcClient::new();
    let stranger = MockPeerVerifier { reported_uid: 0 };
    let state = connector(&dir).connect(&mut client, &stranger);
    assert!(
        matches!(
            state,
            ConnectorState::Unavailable {
                last_error: GnomeIpcError::UnauthorizedPeer {
                    peer_uid: 0,
                    expected_uid: UID
                },
            }
        ),
        "{state:?}"
    );
}

#[test]
fn a_missing_socket_is_reported_by_the_one_dial() {
    let dir = Dir::new("connector");
    let mut client = GnomeIpcClient::new();
    let state = connector(&dir).connect(&mut client, &VERIFIER);
    let ConnectorState::Unavailable { last_error } = state else {
        panic!("expected Unavailable, got {state:?}");
    };
    assert!(matches!(last_error, GnomeIpcError::SocketUnavailable(_)));
    assert!(!client.is_connected());
}

#[test]
fn a_handshake_without_a_snapshot_is_never_reported_connected() {
    let dir = Dir::new("connector");
    let server = serve(bind(&dir, 0o600), vec![7], false);
    let mut client = GnomeIpcClient::new();
    let state = connector(&dir).connect(&mut client, &VERIFIER);
    assert!(
        matches!(state, ConnectorState::Unavailable { .. }),
        "got {state:?}"
    );
    assert!(!client.is_connected());
    server.join().unwrap();
}

/// A connection that breaks before the handshake is answered (an extension caught mid-restart) is
/// reported by the dial that saw it: the next dial, from the driver's tick, takes the new
/// connection.
#[test]
fn a_connection_that_breaks_during_the_handshake_is_reported_once_per_dial() {
    let dir = Dir::new("connector");
    let listener = bind(&dir, 0o600);
    let server = thread::spawn(move || {
        drop(listener.accept().unwrap()); // gone before the handshake is read
        serve(listener, vec![7], true).join().unwrap();
    });
    let mut client = GnomeIpcClient::new();
    let connector = connector(&dir);
    let broken = connector.connect(&mut client, &VERIFIER);
    assert!(
        matches!(broken, ConnectorState::Unavailable { .. }),
        "the break is reported instead of hidden in a retry: {broken:?}"
    );
    assert!(matches!(
        connector.connect(&mut client, &VERIFIER),
        ConnectorState::Connected { epoch, .. } if epoch > 0
    ));
    server.join().unwrap();
}

#[test]
fn reconnect_adopts_the_new_epoch_and_replays_nothing_from_the_old_connection() {
    let dir = Dir::new("connector");
    let server = serve(bind(&dir, 0o600), vec![7, 8], true);
    let connector = connector(&dir);
    let mut client = GnomeIpcClient::new();

    assert!(matches!(
        connector.connect(&mut client, &VERIFIER),
        ConnectorState::Connected { .. }
    ));
    let first_epoch = client.epoch();
    client
        .ingest_event(GnomeEvent::WindowAppeared {
            seq: 1,
            epoch: first_epoch,
            window_id: 11,
        })
        .unwrap();

    client.disconnect();
    assert!(!client.is_connected());

    assert!(matches!(
        connector.connect(&mut client, &VERIFIER),
        ConnectorState::Connected { .. }
    ));
    let second_epoch = client.epoch();
    assert!(second_epoch > first_epoch);
    assert!(
        client.drain_events().is_empty(),
        "events of the dropped connection are discarded"
    );
    assert_eq!(
        client
            .ingest_event(GnomeEvent::WindowAppeared {
                seq: 1,
                epoch: first_epoch,
                window_id: 11,
            })
            .unwrap_err(),
        GnomeIpcError::Fault(IpcFault::StaleEpoch {
            command_epoch: first_epoch,
            active_epoch: second_epoch
        })
    );
    // The new connection's stream starts at seq 1 without a spurious gap.
    client
        .ingest_event(GnomeEvent::WindowAppeared {
            seq: 1,
            epoch: second_epoch,
            window_id: 11,
        })
        .expect("seq restarts at 1 on the new epoch");
    assert_eq!(client.drain_events().len(), 1);
    server.join().unwrap();
}

/// The extension drops a handshaken peer after its policy-owned idle deadline. Nothing is wrong
/// with such a daemon: the loss wakes the loop at once, the next dial takes the next epoch with
/// exactly one snapshot, and nothing is requested in a storm.
#[test]
fn a_peer_dropped_by_the_idle_deadline_redials_once_under_a_new_epoch() {
    let dir = Dir::new("connector");
    let listener = bind(&dir, 0o600);
    let (drop_now, dropped) = mpsc::channel::<()>();
    let server = thread::spawn(move || {
        let mut requests = Vec::new();
        for _ in [7_u64, 8] {
            let (mut stream, _) = listener.accept().unwrap();
            let epoch = ack_hello(&mut stream);
            let mut asked = 0;
            read_frame(&mut stream).unwrap();
            asked += 1;
            let page = one_window_page(epoch, 10);
            write_frame(&mut stream, &serde_json::to_vec(&page).unwrap()).unwrap();
            if requests.is_empty() {
                // The idle drop: the extension closes its end, but only once the test has
                // drained the handshake wake and is waiting for the drop itself.
                dropped.recv().unwrap();
                drop(stream);
            } else {
                // The second connection stays up until the client leaves; count what it sent.
                while read_frame(&mut stream).is_ok() {
                    asked += 1;
                }
            }
            requests.push(asked);
        }
        requests
    });

    let connector = connector(&dir);
    let mut client = GnomeIpcClient::new();
    assert!(matches!(
        connector.connect(&mut client, &VERIFIER),
        ConnectorState::Connected { epoch, .. } if epoch > 0
    ));

    // The handshake wakes the loop once; drain it so only the drop can wake it again.
    client.drain_wake();
    let wake = client.wake_fd().expect("a wake fd");
    let mut fds = [rustix::event::PollFd::new(
        &wake,
        rustix::event::PollFlags::IN,
    )];
    let now = rustix::event::Timespec::try_from(Duration::ZERO).unwrap();
    assert_eq!(
        rustix::event::poll(&mut fds, Some(&now)).unwrap(),
        0,
        "nothing but the drop may wake the loop after the drain"
    );
    assert!(
        client.is_connected(),
        "the peer is still up before the drop"
    );

    // The extension drops the stream; the reader sees the EOF and wakes the loop with no
    // request in flight. Wait for that wake, then for the disconnect it must cause.
    drop_now.send(()).unwrap();
    let timeout = rustix::event::Timespec::try_from(Duration::from_secs(5)).unwrap();
    assert_eq!(
        rustix::event::poll(&mut fds, Some(&timeout)).unwrap(),
        1,
        "the dropped peer must wake the loop"
    );
    assert!(client.drain_events().is_empty());
    assert!(
        !client.is_connected(),
        "the terminal reader error must disconnect, so the driver redials"
    );

    let state = connector.connect(&mut client, &VERIFIER);
    assert!(
        matches!(state, ConnectorState::Connected { epoch, .. } if epoch > 0),
        "{state:?}"
    );
    assert!(client.is_connected());
    drop(client);
    assert_eq!(
        server.join().unwrap(),
        [1, 1],
        "one snapshot request per connection, no resnapshot storm"
    );
}

#[test]
fn previous_protocol_reconnects_with_authenticated_fallback_and_gives_the_same_monitor() {
    let dir = Dir::new("previous");
    let listener = bind(&dir, 0o600);
    let server = thread::spawn(move || {
        let (mut current, _) = listener.accept().unwrap();
        read_frame(&mut current).unwrap();
        write_frame(&mut current,br#"{"type":"refused","payload":{"protocol_version":8,"reason":"Incompatible protocol version. Expected 8"}}"#).unwrap();
        drop(current);
        let (mut old, _) = listener.accept().unwrap();
        let epoch = ack_hello(&mut old);
        read_frame(&mut old).unwrap();
        let mut page = serde_json::to_value(one_window_page(epoch, 10)).unwrap();
        page["payload"]["windows"][0]["output"] = "DP-1".into();
        // An extension of an earlier build says it, and this one does not read it.
        page["payload"]["outputs"][0]["identity"] = serde_json::json!(["Other", "Other", "1"]);
        write_frame(&mut old, &serde_json::to_vec(&page).unwrap()).unwrap();
    });
    let ports = tempfile::tempdir().expect("a folder");
    let dell = monitor_cases().remove(0);
    write_kernel_ports(ports.path(), &dell.monitors);
    let mut client = GnomeIpcClient::new().with_kernel_ports(ports.path().into());
    let state = connector(&dir).connect(&mut client, &VERIFIER);
    let ConnectorState::Connected { snapshot, .. } = state else {
        panic!("previous release could not connect: {state:?}")
    };
    let identity = snapshot.outputs[0].identity.as_ref().expect("an EDID");
    assert_eq!(identity.key(), "del-a0b1-0012ab34");
    // The name on the screen is the one of the monitor; the window finds its output by the port.
    assert_eq!(snapshot.outputs[0].name, identity.label());
    assert_eq!(snapshot.outputs[0].connector.as_deref(), Some("DP-1"));
    assert_eq!(snapshot.windows[0].output, Some(snapshot.outputs[0].output));
    assert_eq!(snapshot.windows.len(), 1);
    server.join().unwrap();
    // The files may be new already: the Shell runs the old ones until the next login.
    let probe = GnomeWaylandAdapter::with_client(client).probe();
    assert!(probe.is_available());
    assert!(!probe.degraded_operations().is_empty());
}

/// The version of the peer is taken from its refusal, and only an accepted one is dialed again.
#[test]
fn an_extension_older_than_every_accepted_protocol_is_refused() {
    let dir = Dir::new("ancient");
    let listener = bind(&dir, 0o600);
    let server = thread::spawn(move || {
        let (mut peer, _) = listener.accept().unwrap();
        read_frame(&mut peer).unwrap();
        write_frame(&mut peer, br#"{"type":"refused","payload":{"protocol_version":7,"reason":"Incompatible protocol version. Expected 7"}}"#).unwrap();
        listener
    });
    let mut client = GnomeIpcClient::new();
    let state = connector(&dir).connect(&mut client, &VERIFIER);
    assert!(
        matches!(
            state,
            ConnectorState::Unavailable {
                last_error: GnomeIpcError::Fault(IpcFault::IncompatibleVersion { expected: 7, .. })
            }
        ),
        "{state:?}"
    );
    let listener = server.join().unwrap();
    listener.set_nonblocking(true).unwrap();
    assert!(listener.accept().is_err(), "no second dial");
}
