// SPDX-License-Identifier: GPL-3.0-or-later
//! Scripted-peer helpers shared by the GNOME tests: frame I/O and the handshake acknowledgement.

#![allow(dead_code, reason = "each test binary uses its own part")]

use std::os::unix::net::UnixStream;

use crate::protocol::{GnomeCommand, GnomeResponse, HandshakePayload};
use crate::transport::{read_frame, write_frame};
use tessera_backend::capabilities::BackendOperation;

pub fn send(sock: &mut UnixStream, response: &GnomeResponse) {
    write_frame(sock, &serde_json::to_vec(response).unwrap()).expect("write a frame");
}

pub fn receive(sock: &mut UnixStream) -> GnomeCommand {
    GnomeCommand::from_frame(&read_frame(sock).expect("read a frame"))
        .expect("a command")
        .0
}

/// The acknowledgement of `hello`: its payload echoed (so the peer announces what the client
/// announced) with a session token of its epoch and no role.
pub fn ack_response(hello: HandshakePayload) -> GnomeResponse {
    GnomeResponse::HandshakeAck(HandshakePayload {
        session_token: Some(format!("token-{}", hello.session_epoch)),
        role: None,
        ..hello
    })
}

/// Echoes the epoch the client selected for this handshake.
pub fn ack_hello(sock: &mut UnixStream) -> u64 {
    let GnomeCommand::Handshake(hello) = receive(sock) else {
        panic!("handshake expected");
    };
    let epoch = hello.session_epoch;
    send(sock, &ack_response(hello));
    epoch
}

/// The acknowledgement a shell of `epoch` sends for `hello`.
pub fn ack_for_epoch(hello: HandshakePayload, epoch: u64) -> GnomeResponse {
    ack_response(HandshakePayload {
        session_epoch: epoch,
        ..hello
    })
}

/// Reads the client's handshake and acknowledges it as a shell of `epoch`.
pub fn ack_epoch(sock: &mut UnixStream, epoch: u64) {
    let GnomeCommand::Handshake(hello) = receive(sock) else {
        panic!("handshake expected");
    };
    send(sock, &ack_for_epoch(hello, epoch));
}

/// Reads the client's handshake and acknowledges it, announcing `ops` instead of the echoed
/// operations when given. Returns the epoch.
pub fn ack_handshake(sock: &mut UnixStream, ops: Option<&[BackendOperation]>) -> u64 {
    match receive(sock) {
        GnomeCommand::Handshake(mut hello) => {
            let epoch = hello.session_epoch;
            if let Some(ops) = ops {
                hello.supported_operations = ops.iter().map(|op| op.as_str().to_owned()).collect();
            }
            send(sock, &ack_response(hello));
            epoch
        }
        other => panic!("expected Handshake, got {other:?}"),
    }
}
