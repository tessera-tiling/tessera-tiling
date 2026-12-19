// SPDX-License-Identifier: GPL-3.0-or-later
//! KWin adapter errors: the IPC error every client, service and session call reports, and its `BackendError` mapping.

use crate::adapter::{KWIN_WAYLAND_SLUG, script_absent};
use tessera_backend::BackendError;
use tessera_backend_bridge::IpcFault;
use tessera_backend_bridge::fault_error;

/// Specific errors returned by KWin IPC validation and decoding.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum KWinIpcError {
    /// A fault both compositor bridges share.
    #[error(transparent)]
    Fault(#[from] IpcFault),
    #[error(
        "{peer} cannot be proven to be the compositor: the session bus reports which connection owns org.kde.KWin, never which executable it is"
    )]
    UnverifiableOrigin { peer: String },
    #[error("{peer} does not own org.kde.KWin")]
    PeerNotOwner { peer: String },
    #[error("{0}")]
    ProcessLookup(String),
    #[error("{0}")]
    ProcessAttestation(String),
    #[error("cannot resolve the owner of org.kde.KWin: {0}")]
    OwnerQuery(String),
    #[error("stale owner query: session epoch changed while resolving")]
    StaleOwnerQuery,
    #[error("no connection owns org.kde.KWin: the caller cannot be the compositor")]
    NoOwner,
    #[error("frame too large: {bytes} bytes (limit {limit})")]
    FrameTooLarge { bytes: usize, limit: usize },
    #[error("malformed frame: {0}")]
    MalformedFrame(String),
    #[error("the script did not answer in time")]
    Timeout,
    #[error("D-Bus error: {0}")]
    Bus(String),
    /// Another process already owns [`BUS_NAME`](crate::protocol::BUS_NAME): it, not this daemon, is what the script
    /// talks to.
    #[error(
        "app.tesseratiling.Tessera.KWin is already owned by another process on the session bus"
    )]
    NameTaken,
    #[error("failed to create wakeup self-pipe: {0}")]
    WakePipe(String),
}

pub(crate) fn snapshot_error(error: KWinIpcError) -> BackendError {
    match error {
        // A frame the peer sent that does not parse or hold up is malformed, not a bridge fault.
        KWinIpcError::Fault(fault) => {
            fault_error("snapshot", fault, || BackendError::UnavailableBackend {
                id: KWIN_WAYLAND_SLUG,
                reason: script_absent(),
            })
        }
        other => BackendError::malformed("snapshot", other.to_string()),
    }
}

impl From<KWinIpcError> for BackendError {
    fn from(error: KWinIpcError) -> Self {
        snapshot_error(error)
    }
}

pub(crate) fn hotkey_error(error: KWinIpcError) -> BackendError {
    match error {
        KWinIpcError::Fault(IpcFault::Disconnected) => BackendError::UnavailableBackend {
            id: KWIN_WAYLAND_SLUG,
            reason: script_absent(),
        },
        other => BackendError::protocol(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
            other.to_string(),
        ),
    }
}

pub(crate) fn protocol_error(error: KWinIpcError) -> BackendError {
    BackendError::protocol(
        tessera_backend::BackendOperation::WindowObserve,
        error.to_string(),
    )
}
