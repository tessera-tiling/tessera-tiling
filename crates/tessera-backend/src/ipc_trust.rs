// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared peer attestation contract for local compositor IPC channels.

/// Typed refusal returned by [`PeerAttestor::attest`].
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PeerRefusal {
    /// The peer runs under a different user id than expected.
    #[error("unauthorized peer uid {peer_uid} (expected {expected_uid})")]
    ForeignUid { peer_uid: u32, expected_uid: u32 },
    /// The peer's process identity could not be verified.
    #[error("unverifiable peer origin: {0}")]
    UnverifiableProcess(String),
    /// The peer's executable binary was replaced or deleted.
    #[error("peer executable is no longer present on disk")]
    DeletedExecutable,
    /// The peer's credentials could not be read from the transport.
    #[error("peer credentials unavailable: {0}")]
    CredentialsUnavailable(String),
}

/// Verifies whether a peer `P` on an IPC channel is authorized to speak for the compositor.
pub trait PeerAttestor<P: ?Sized>: Send + Sync {
    /// Checks `peer`, returning `Ok(())` when authorized or a typed [`PeerRefusal`] otherwise.
    fn attest(&self, peer: &P) -> Result<(), PeerRefusal>;
}
