// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! `RawPeer::recv_type` against a scripted peer on a local socket (host only, no Shell): a
//! `refused` frame must fail the helper, naming the extension's reason and the protocol version it
//! expects, instead of being skipped into an `UnexpectedEof`. Other types stay skipped.

use tessera_backend_gnome::doubles::gnome_live;

use std::io::Write;
use std::os::unix::net::UnixListener;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::thread;

use gnome_live::RawPeer;
use serde_json::{Value, json};
use tessera_backend_gnome::protocol::PROTOCOL_VERSION;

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
