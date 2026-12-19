// SPDX-License-Identifier: GPL-3.0-or-later
//! GNOME adapter errors: the IPC error of the extension link, the bridge error, and their `BackendError` mappings.

use crate::adapter::GNOME_WAYLAND_SLUG;
use tessera_backend::{BackendError, UnavailableReason};
use tessera_backend_bridge::IpcFault;
use tessera_backend_bridge::fault_error;

/// Specific errors returned by IPC validation and decoding.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum GnomeIpcError {
    /// A fault both compositor bridges share.
    #[error(transparent)]
    Fault(#[from] IpcFault),
    #[error("peer UID mismatch: peer {peer_uid} does not match caller {expected_uid}")]
    UnauthorizedPeer { peer_uid: u32, expected_uid: u32 },
    #[error("could not read kernel peer credentials: {0}")]
    PeerCredentialsUnavailable(String),
    #[error("socket I/O error: {0}")]
    Io(String),
    /// The wake self-pipe could not be created (descriptor exhaustion): permanent, never retried.
    #[error("failed to create wakeup self-pipe: {0}")]
    WakePipe(String),
    #[error("cannot reach the extension socket: {0}")]
    SocketUnavailable(String),
    #[error("extension socket mode {mode:o} is open to group or others; expected owner-only")]
    InsecureSocket { mode: u32 },
    #[error("move outcome not received before the deadline")]
    Timeout,
    #[error("more than {limit} events interleaved before the move outcome")]
    InterleavedEventLimit { limit: usize },
    #[error("unexpected response: expected {expected}, got {got}")]
    UnexpectedResponse { expected: &'static str, got: String },
    #[error("no valid display monitors reported by the extension")]
    NoValidMonitor,
    /// The extension has a controller already (another daemon, or any same-user process that
    /// handshook first): it admits exactly one and refuses the rest.
    #[error("the extension already has a controller; only one is admitted at a time")]
    ControllerBusy,
    /// The extension acknowledged a handshake without the session token that protocol 4 requires.
    #[error("the extension did not issue a session token")]
    MissingSessionToken,
    /// The extension answered a read with a refusal instead of its data.
    #[error("the extension refused the request: {0}")]
    Refused(String),
}

#[derive(Debug, thiserror::Error)]
pub enum GnomeBridgeError {
    #[error(transparent)]
    Snapshot(GnomeIpcError),
    #[error(transparent)]
    Mutation(GnomeIpcError),
}

impl From<IpcFault> for GnomeBridgeError {
    fn from(fault: IpcFault) -> Self {
        Self::Snapshot(fault.into())
    }
}

impl From<GnomeBridgeError> for BackendError {
    fn from(error: GnomeBridgeError) -> Self {
        match error {
            GnomeBridgeError::Snapshot(err) => read_error("snapshot", err),
            GnomeBridgeError::Mutation(err) => protocol_error(err),
        }
    }
}

/// The extension is not there: the one answer every operation gives while it is, so a gone
/// Shell is never mistaken for a refusal or an applied outcome.
pub(crate) fn extension_gone() -> BackendError {
    BackendError::UnavailableBackend {
        id: GNOME_WAYLAND_SLUG,
        reason: UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::ShellExtension,
        },
    }
}

pub(crate) fn protocol_error(error: GnomeIpcError) -> BackendError {
    BackendError::protocol(
        tessera_backend::BackendOperation::WindowObserve,
        error.to_string(),
    )
}

/// A failed read of the extension: a gone Shell is the absent integration, any other failure
/// names the read that could not be understood.
pub(crate) fn read_error(read: &'static str, error: GnomeIpcError) -> BackendError {
    match error {
        GnomeIpcError::Io(_) => extension_gone(),
        GnomeIpcError::Refused(detail) => BackendError::UnavailableBackend {
            id: GNOME_WAYLAND_SLUG,
            reason: UnavailableReason::PeerRefused {
                kind: tessera_backend::IntegrationKind::ShellExtension,
                detail,
            },
        },
        // A frame the extension sent that does not parse is a malformed read, not a bridge fault.
        GnomeIpcError::Fault(fault) => fault_error(read, fault, extension_gone),
        other => BackendError::malformed(read, other.to_string()),
    }
}
