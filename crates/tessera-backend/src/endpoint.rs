// SPDX-License-Identifier: GPL-3.0-or-later
//! Pre-selection compositor endpoint lifecycle for backends that speak to a
//! compositor-side script or shell extension.

use std::time::Duration;

/// Diagnostic notice emitted while an endpoint prepares or refuses a peer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EndpointNotice {
    /// A peer contacted the endpoint but failed origin verification.
    PeerUnverified { peer: String, detail: String },
    /// A peer contacted the endpoint with an incompatible protocol or version.
    PeerIncompatible { peer: String, detail: String },
    /// The local origin verifier could not read its own user identity.
    OriginUnreadable { detail: String },
}

/// Typed failure returned by [`CompositorEndpoint`].
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum EndpointError {
    /// The endpoint's well-known IPC or bus name is already held by another process.
    #[error("endpoint name already taken")]
    NameTaken,
    /// Transport or startup failure while preparing the endpoint.
    #[error("endpoint startup failed: {0}")]
    Startup(String),
}

/// Pre-selection endpoint contract for compositor-integrated backends.
pub trait CompositorEndpoint: Send + Sync {
    /// Prepares the endpoint for a controller session (claims bus names / dials extension)
    /// and waits up to `grace` for any initial handshake.
    fn prepare_controller(
        &self,
        grace: Duration,
        on_notice: &(dyn Fn(EndpointNotice) + Send + Sync),
    ) -> Result<(), EndpointError>;

    /// Prepares the endpoint for a read-only inspection run without claiming controller names.
    fn prepare_inspection(&self) -> Result<(), EndpointError> {
        Ok(())
    }
}
