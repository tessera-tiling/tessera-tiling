// SPDX-License-Identifier: GPL-3.0-or-later
//! The wake descriptor the reader thread signals on.

use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use tessera_backend::registry::{BackendEvent, BackendFactory};
use tessera_backend_bridge::IpcFault;
use tessera_core::layout::WindowId;

use crate::support::scripted_peer::ScriptedPeer;
use crate::{contract_output, window_dto};
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::protocol::{GnomeCommand, GnomeEvent, GnomeResponse, GnomeSnapshotPage};
use tessera_backend_gnome::transport::{read_frame, write_frame};

/// Longest a wake may take to show on the descriptor; a failing test waits this long.
const WAKE_TIMEOUT: Duration = Duration::from_secs(5);

/// Whether `fd` is readable within `timeout`; it polls, so the wake byte stays unread.
fn readable(fd: &OwnedFd, timeout: Duration) -> bool {
    let mut fds = [PollFd::new(fd, PollFlags::IN)];
    let timeout = Timespec::try_from(timeout).expect("poll timeout");
    let ready = poll(&mut fds, Some(&timeout)).expect("poll the duplicated wake fd");
    ready == 1 && fds[0].revents().contains(PollFlags::IN)
}

/// A pushed event makes `wake_fd` readable, so the app loop sleeps while idle instead
/// of querying the inventory 62 times a second. The peer pushes it on its own, with no command of
/// ours in flight and no driver call before the poll: only a reader of the socket can notice.
/// Draining the events clears readability.
#[test]
fn a_pushed_event_makes_the_wake_fd_readable_and_draining_clears_it() {
    let (push, pushed) = mpsc::channel::<GnomeEvent>();
    let (client, server) = ScriptedPeer::echoing().connect(move |peer, _| {
        while let Ok(event) = pushed.recv() {
            write_frame(peer, &serde_json::to_vec(&event).unwrap()).unwrap();
        }
    });
    let epoch = client.epoch();
    let adapter = GnomeWaylandAdapter::with_client(client);
    let driver = adapter.open(&adapter.probe()).expect("connected");
    let wake_fd = driver
        .wake_fd()
        .expect("driver must provide a wake_fd")
        .try_clone_to_owned()
        .expect("duplicate the wake fd");

    // The handshake woke the loop once: draining it is the baseline, so only the push below can
    // make the descriptor readable again.
    assert!(driver.events().expect("events drain").is_empty());
    assert!(
        !readable(&wake_fd, Duration::ZERO),
        "idle descriptor must not be readable before events arrive"
    );

    push.send(GnomeEvent::WindowAppeared {
        seq: 1,
        epoch,
        window_id: 42,
    })
    .unwrap();
    assert!(
        readable(&wake_fd, WAKE_TIMEOUT),
        "an event the extension pushes while idle must make the descriptor readable"
    );

    let events = driver.events().expect("events drain");
    assert!(
        matches!(
            events.as_slice(),
            [BackendEvent::WindowAppeared(window)] if *window == WindowId::new(42)
        ),
        "{events:?}"
    );
    assert!(
        !readable(&wake_fd, Duration::ZERO),
        "descriptor must be drained after events() returns"
    );
    drop(push);
    server.join().unwrap();
}

/// An undecodable frame preceding a valid event does not stall draining: the invalid frame is
/// skipped and the valid event is delivered in the same call, with wake_fd drained.
#[test]
fn undecodable_frame_does_not_stall_subsequent_event_delivery() {
    let (push, pushed) = mpsc::channel::<Vec<u8>>();
    let (client, server) = ScriptedPeer::echoing().connect(move |peer, _| {
        while let Ok(frame_bytes) = pushed.recv() {
            write_frame(peer, &frame_bytes).unwrap();
        }
    });
    let epoch = client.epoch();
    let adapter = GnomeWaylandAdapter::with_client(client);
    let driver = adapter.open(&adapter.probe()).expect("connected");
    let wake_fd = driver
        .wake_fd()
        .expect("driver must provide a wake_fd")
        .try_clone_to_owned()
        .expect("duplicate the wake fd");

    assert!(driver.events().expect("events drain").is_empty());
    assert!(!readable(&wake_fd, Duration::ZERO));

    // Send an undecodable frame followed by a valid event E.
    let undecodable = br#"{"event":"UnknownFutureEvent","field":123}"#;
    let valid_event = serde_json::to_vec(&GnomeEvent::WindowAppeared {
        seq: 1,
        epoch,
        window_id: 42,
    })
    .unwrap();

    push.send(undecodable.to_vec()).unwrap();
    push.send(valid_event).unwrap();

    assert!(
        readable(&wake_fd, WAKE_TIMEOUT),
        "valid event must make the descriptor readable"
    );

    let events = driver.events().expect("events drain");
    assert!(
        matches!(
            events.as_slice(),
            [BackendEvent::WindowAppeared(window)] if *window == WindowId::new(42)
        ),
        "expected valid event E delivered in one events() call, got {events:?}"
    );
    assert!(
        !readable(&wake_fd, Duration::ZERO),
        "descriptor must be drained after events() returns"
    );

    drop(push);
    server.join().unwrap();
}

/// A peer that hangs up while the app is idle wakes it as well: the loss is learned at once, not
/// at the next heartbeat.
#[test]
fn a_peer_hangup_wakes_the_wake_fd() {
    let (hang_up, hung_up) = mpsc::channel::<()>();
    let (mut client, server) = ScriptedPeer::echoing().connect(move |_, _| {
        let _ = hung_up.recv();
    });
    let wake_fd = client
        .wake_fd()
        .expect("a wake fd")
        .try_clone_to_owned()
        .expect("duplicate the wake fd");
    assert!(client.drain_events().is_empty());
    assert!(
        !readable(&wake_fd, Duration::ZERO),
        "idle descriptor must not be readable before the hang-up"
    );

    drop(hang_up);
    assert!(
        readable(&wake_fd, WAKE_TIMEOUT),
        "a hang-up while idle must make the descriptor readable"
    );
    server.join().unwrap();
}

/// Dropping the client ends its reader thread and closes the socket: the peer reads EOF instead of
/// waiting on a connection a leaked reader would keep open.
#[test]
fn dropping_the_client_ends_its_reader_and_closes_the_socket() {
    let (seen, peer_saw) = mpsc::channel();
    let (stalled, reader_stalled) = mpsc::channel();
    let (client, server) = ScriptedPeer::echoing().connect(move |peer, _| {
        peer.set_read_timeout(Some(WAKE_TIMEOUT)).unwrap();
        peer.set_write_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        // Write until the socket stops taking frames: once the reader channel (MAX_INTERLEAVED_EVENTS
        // = 4096) is full the reader blocks in `send()` and stops draining, so the socket fills up and
        // a write times out. Wake bytes are no proof: `wake` drops them when the pipe is full.
        let event = GnomeEvent::WindowAppeared {
            seq: 1,
            epoch: 1,
            window_id: 1,
        };
        let bytes = serde_json::to_vec(&event).unwrap();
        while write_frame(peer, &bytes).is_ok() {}
        stalled.send(()).unwrap();
        seen.send(read_frame(peer)).unwrap();
    });

    reader_stalled
        .recv_timeout(WAKE_TIMEOUT)
        .expect("the reader must stop draining the socket once its channel is full");
    // On its own thread: a reader that never ended would block the drop for good.
    let (dropped, client_dropped) = mpsc::channel();
    thread::spawn(move || {
        drop(client);
        dropped.send(()).unwrap();
    });
    client_dropped
        .recv_timeout(WAKE_TIMEOUT)
        .expect("dropping the client must end its reader thread");
    // Frames still queued unread on the client's side make the close a reset instead of a clean EOF;
    // either way the peer sees the socket gone, not a read timeout.
    let closed = peer_saw
        .recv_timeout(WAKE_TIMEOUT)
        .expect("the peer reads")
        .unwrap_err();
    assert!(
        matches!(
            closed,
            GnomeIpcError::Fault(IpcFault::Disconnected) | GnomeIpcError::Io(_)
        ),
        "the socket must be closed once the client is gone: {closed:?}"
    );
    server.join().unwrap();
}

/// The wake descriptor is the session's, not the connection's: a reconnect keeps it, and the new
/// connection's reader signals on it.
#[test]
fn a_reconnect_keeps_the_wake_descriptor_and_the_new_reader_signals_on_it() {
    let (mut client, first) = ScriptedPeer::echoing().connect(|_, _| {});
    let before = client.wake_fd().expect("a wake fd").as_raw_fd();
    first.join().unwrap();

    let (push, pushed) = mpsc::channel::<GnomeEvent>();
    let second = ScriptedPeer::echoing().redial(&mut client, move |peer, _| {
        while let Ok(event) = pushed.recv() {
            write_frame(peer, &serde_json::to_vec(&event).unwrap()).unwrap();
        }
    });
    assert_eq!(
        client.wake_fd().expect("a wake fd").as_raw_fd(),
        before,
        "one descriptor for the whole session"
    );

    let wake_fd = client
        .wake_fd()
        .expect("a wake fd")
        .try_clone_to_owned()
        .expect("duplicate the wake fd");
    assert!(client.drain_events().is_empty());
    assert!(
        !readable(&wake_fd, Duration::ZERO),
        "idle descriptor must not be readable after the reconnect"
    );

    push.send(GnomeEvent::WindowAppeared {
        seq: 1,
        epoch: client.epoch(),
        window_id: 7,
    })
    .unwrap();
    assert!(
        readable(&wake_fd, WAKE_TIMEOUT),
        "an event of the new connection must wake the same descriptor"
    );
    assert_eq!(client.drain_events().len(), 1);
    drop(push);
    second.join().unwrap();
}

/// Only what the extension pushes wakes the loop. The reply to our own command must not: every
/// tick's snapshot would call for the next tick.
#[test]
fn a_reply_to_our_own_command_does_not_wake_the_wake_fd() {
    let (hold, held) = mpsc::channel::<()>();
    let (mut client, server) = ScriptedPeer::echoing().connect(move |peer, _| {
        let req = read_frame(peer).expect("the page request");
        let GnomeCommand::RequestSnapshotPage { epoch, .. } = GnomeCommand::from_frame(&req)
            .map(|(command, _)| command)
            .unwrap()
        else {
            panic!("a page request expected");
        };
        let page = GnomeResponse::SnapshotPage(GnomeSnapshotPage {
            epoch,
            page_index: 0,
            total_pages: 1,
            windows: vec![window_dto(7)],
            outputs: vec![contract_output()],
            active_workspace: 1,
            workspaces_count: 1,
            workspace_keys: Vec::new(),
            focused_window: None,
        });
        write_frame(peer, &serde_json::to_vec(&page).unwrap()).unwrap();
        // Stays connected: its hang-up is a wake of its own.
        let _ = held.recv();
    });
    let wake_fd = client
        .wake_fd()
        .expect("a wake fd")
        .try_clone_to_owned()
        .expect("duplicate the wake fd");
    assert!(client.drain_events().is_empty());

    client.fetch_snapshot().expect("snapshot");
    assert!(
        !readable(&wake_fd, Duration::from_millis(250)),
        "a reply to our own command must not wake the loop"
    );
    drop(hold);
    server.join().unwrap();
}
