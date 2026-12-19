// SPDX-License-Identifier: GPL-3.0-or-later
//! A peer on a socketpair that acknowledges the client's handshake and then runs a script on its
//! end of the socket, which it drops afterwards. `ScriptedPeer` is the one place that owns the
//! socketpair, the handshake read, the acknowledgement and the client's `connect`; a test supplies
//! the handshake it wants answered and the script that follows.

#![allow(dead_code, reason = "each test binary uses its own part")]

use std::os::unix::net::UnixStream;
use std::thread::{self, JoinHandle};

use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::protocol::{GnomeCommand, HandshakePayload};
use tessera_backend_gnome::transport::UnixTransport;

use super::MockPeerVerifier;
use tessera_backend_gnome::doubles::peer::{ack_response, receive, send};

pub struct ScriptedPeer {
    answer: Box<dyn FnOnce(&mut HandshakePayload) + Send>,
}

impl ScriptedPeer {
    /// Acknowledges what the client offered, so the peer announces what the client announced.
    pub fn echoing() -> Self {
        Self::answering(|_| {})
    }

    /// Acknowledges `operations` instead of what the client offered.
    pub fn announcing(operations: Vec<String>) -> Self {
        Self::answering(move |ack| ack.supported_operations = operations)
    }

    /// Acknowledges the offered handshake after `change` altered it.
    pub fn answering(change: impl FnOnce(&mut HandshakePayload) + Send + 'static) -> Self {
        Self {
            answer: Box::new(change),
        }
    }

    /// Dials `client` to this peer. The thread runs `script(socket, epoch)` once the handshake is
    /// acknowledged, `epoch` being the one the client offered, and drops the socket afterwards.
    pub fn dial<T: Send + 'static>(
        self,
        client: &mut GnomeIpcClient,
        script: impl FnOnce(&mut UnixStream, u64) -> T + Send + 'static,
    ) -> (Result<HandshakePayload, GnomeIpcError>, JoinHandle<T>) {
        let (client_sock, mut server_sock) = UnixStream::pair().expect("socketpair");
        let server = thread::spawn(move || {
            let GnomeCommand::Handshake(mut ack) = receive(&mut server_sock) else {
                panic!("handshake expected");
            };
            let epoch = ack.session_epoch;
            (self.answer)(&mut ack);
            send(&mut server_sock, &ack_response(ack));
            script(&mut server_sock, epoch)
        });
        let connected = client.connect(
            UnixTransport::new(client_sock),
            &MockPeerVerifier { reported_uid: 1000 },
            1000,
        );
        (connected, server)
    }

    /// As [`ScriptedPeer::dial`], the connection being expected to succeed.
    pub fn redial<T: Send + 'static>(
        self,
        client: &mut GnomeIpcClient,
        script: impl FnOnce(&mut UnixStream, u64) -> T + Send + 'static,
    ) -> JoinHandle<T> {
        let (connected, server) = self.dial(client, script);
        connected.expect("connect");
        server
    }

    /// A new client connected to this peer.
    pub fn connect<T: Send + 'static>(
        self,
        script: impl FnOnce(&mut UnixStream, u64) -> T + Send + 'static,
    ) -> (GnomeIpcClient, JoinHandle<T>) {
        let mut client = GnomeIpcClient::new();
        let server = self.redial(&mut client, script);
        (client, server)
    }
}
