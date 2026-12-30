// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! `RawPeer::recv_type` against a scripted peer on a local socket (host only, no Shell): a
//! `refused` frame must fail the helper, naming the extension's reason and the protocol version it
//! expects, instead of being skipped into an `UnexpectedEof`. Other types stay skipped.
//! `resting` against a scripted Shell that frames and places a window after it first lists it.

use crate::support::MockPeerVerifier;
use tessera_backend_gnome::doubles::gnome_live;

use std::io::Write;
use std::os::unix::net::{UnixListener, UnixStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::thread;

use gnome_live::{RawPeer, applied, resting, window_titled};
use serde_json::{Value, json};
use tessera_backend::facets::WindowInfo;
use tessera_backend::operation::OperationId;
use tessera_backend_bridge::{WireRect, submit_and_observe_geometry};
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::doubles::dto::{rect, window_dto};
use tessera_backend_gnome::doubles::fake_shell::one_window_page;
use tessera_backend_gnome::doubles::peer::{ack_handshake, send};
use tessera_backend_gnome::doubles::transport::submitted;
use tessera_backend_gnome::protocol::{
    GnomeCommand, GnomeResponse, GnomeWindowDto, OperationReply, PROTOCOL_VERSION,
};
use tessera_backend_gnome::transport::{UnixTransport, read_frame};
use tessera_core::geometry::Rect;

/// A peer that writes `frames` (4-byte big-endian length, JSON) to its first client, then closes.
fn peer_sending(frames: Vec<Value>) -> (RawPeer, thread::JoinHandle<()>, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let path = dir.path().join("peer.sock");
    let listener = UnixListener::bind(&path).expect("a listening socket");
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("the helper connects");
        for frame in frames {
            let body = serde_json::to_vec(&frame).unwrap();
            let mut bytes = u32::try_from(body.len()).unwrap().to_be_bytes().to_vec();
            bytes.extend_from_slice(&body);
            stream.write_all(&bytes).expect("a frame to the helper");
        }
    });
    (RawPeer::connect(&path), server, dir)
}

const REASON: &str = "Incompatible protocol version";

#[test]
fn a_refused_frame_fails_loudly_with_its_reason_and_the_expected_version() {
    let refused = json!({
        "type": "refused",
        "payload": { "reason": REASON, "protocol_version": PROTOCOL_VERSION },
    });
    let (mut peer, server, _dir) = peer_sending(vec![refused]);

    let panicked = catch_unwind(AssertUnwindSafe(|| {
        peer.recv_type("handshake_ack").expect("a handshake_ack")
    }))
    .expect_err("a refused frame must not be skipped to the EOF");
    server.join().unwrap();

    let message = panicked
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panicked.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .expect("a textual panic message");
    assert!(message.contains(REASON), "carries the reason: {message}");
    assert!(
        message.contains(&PROTOCOL_VERSION.to_string()),
        "carries the expected version: {message}"
    );
}

#[test]
fn frames_of_other_types_are_still_skipped() {
    let (mut peer, server, _dir) = peer_sending(vec![
        json!({ "type": "event", "payload": { "kind": "window_opened" } }),
        json!({ "type": "something_new", "payload": {} }),
        json!({ "type": "handshake_ack", "payload": { "session_epoch": 3 } }),
    ]);

    let frame = peer.recv_type("handshake_ack").expect("the ack");
    server.join().unwrap();

    assert_eq!(frame["payload"]["session_epoch"], 3, "{frame}");
}

/// Moves the window that `ready` returns by 40 px right and 30 px down, on a Shell that lists it
/// once without its title bar and place, as Mutter can list an XWayland window. Returns the frame
/// asked for and the frame read after the move settled.
fn moved_and_reread(ready: fn(&mut GnomeIpcClient, &str) -> WindowInfo) -> (Rect, Rect) {
    let (client_sock, mut shell_sock) = UnixStream::pair().expect("socketpair");
    let shell = thread::spawn(move || {
        let epoch = ack_handshake(&mut shell_sock, None);
        let mut frame = WireRect::new(0, 32, 500, 400);
        let mut listings = 0;
        // The client dropping its end of the socket ends the loop.
        while let Ok(request) = read_frame(&mut shell_sock) {
            let reply = match GnomeCommand::from_frame(&request).expect("a command").0 {
                GnomeCommand::RequestSnapshotPage { .. } => {
                    listings += 1;
                    if listings == 2 {
                        frame = WireRect::new(710, 338, 500, 437);
                    }
                    let mut reply = one_window_page(epoch, 7);
                    if let GnomeResponse::SnapshotPage(page) = &mut reply {
                        page.windows = vec![GnomeWindowDto {
                            frame,
                            title: Some("x11".into()),
                            ..window_dto(7)
                        }];
                    }
                    reply
                }
                GnomeCommand::MoveResizeWindow {
                    operation_id,
                    frame: target,
                    ..
                } => {
                    frame = target;
                    GnomeResponse::OperationOutcome(OperationReply::Applied {
                        operation_id,
                        observed_frame: Some(frame),
                        signal_monotonic_us: None,
                    })
                }
                other => panic!("a snapshot or a move, got {other:?}"),
            };
            send(&mut shell_sock, &reply);
        }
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

    let window = ready(&mut client, "x11");
    let at = window.frame;
    let asked = rect(at.x() + 40, at.y() + 30, at.width(), at.height());
    let outcome = applied(
        submitted(&mut client, |t| {
            submit_and_observe_geometry(t, epoch, OperationId::FIRST, window.window, asked)
        })
        .unwrap(),
    );
    assert_eq!(outcome.effective, asked);
    let snapshot = client.fetch_snapshot().unwrap();
    let reread = snapshot.window(window.window).unwrap().frame;
    drop(client);
    shell.join().unwrap();
    (asked, reread)
}

#[test]
fn a_window_at_rest_keeps_the_move_that_its_first_place_would_undo() {
    let (asked, reread) = moved_and_reread(window_titled);
    assert_eq!(asked, rect(40, 62, 500, 400));
    assert_eq!(
        reread,
        rect(710, 338, 500, 437),
        "the Shell places the window after a move that came too early"
    );

    let (asked, reread) = moved_and_reread(resting);
    assert_eq!(asked, rect(750, 368, 500, 437));
    assert_eq!(reread, asked);
}
