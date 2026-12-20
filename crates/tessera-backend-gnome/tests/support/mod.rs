// SPDX-License-Identifier: GPL-3.0-or-later
//! Test doubles shared by the GNOME integration tests.

pub mod hotkey_shell;
pub mod scripted_peer;
pub mod tick;

/// The crate directory at run time: Nextest remaps it to the guest checkout, so a
/// relocated replay reads the guest fixtures instead of the build host path.
pub fn manifest_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR")
            .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_string()),
    )
}
pub mod scripted_peer;
pub mod tick;

use std::os::unix::net::UnixStream;

use tessera_backend_gnome::error::GnomeIpcError;
use tessera_backend_gnome::transport::{PeerCredentials, PeerVerifier};

/// Test verifier for mocking peer credentials.
#[derive(Clone, Copy, Debug)]
pub struct MockPeerVerifier {
    pub reported_uid: u32,
}

impl PeerVerifier for MockPeerVerifier {
    fn verify(
        &self,
        _stream: &UnixStream,
        expected_uid: u32,
    ) -> Result<PeerCredentials, GnomeIpcError> {
        if self.reported_uid != expected_uid {
            return Err(GnomeIpcError::UnauthorizedPeer {
                peer_uid: self.reported_uid,
                expected_uid,
            });
        }
        Ok(PeerCredentials {
            uid: self.reported_uid,
            pid: Some(1234),
            gid: Some(1000),
        })
    }
}
