// SPDX-License-Identifier: GPL-3.0-or-later
//! The faults of the channel to a compositor script or shell extension, and what each one means
//! to the daemon.

use crate::BackendError;
use crate::events::gate::EventSequenceGap;

/// The faults both bridges raise with the same fields and the same message. Each adapter's own
/// error embeds it as `Fault`, next to what only that adapter can fail with.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum IpcFault {
    #[error("protocol version mismatch: found {found}, expected {expected}")]
    IncompatibleVersion { found: u32, expected: u32 },
    #[error("frame size {bytes} exceeds limit of {limit} bytes")]
    FrameTooLarge { bytes: usize, limit: usize },
    #[error("window inventory page count {count} exceeds limit of {limit} windows")]
    PageTooLarge { count: usize, limit: usize },
    #[error("window inventory announces {count} pages, more than the limit of {limit}")]
    TooManyPages { count: usize, limit: usize },
    #[error("stale epoch: command epoch {command_epoch} does not match active {active_epoch}")]
    StaleEpoch {
        command_epoch: u64,
        active_epoch: u64,
    },
    #[error("event sequence gap detected: expected {expected_seq}, observed {observed_seq}")]
    SequenceGap {
        expected_seq: u64,
        observed_seq: u64,
    },
    #[error("extension IPC disconnected or absent")]
    Disconnected,
    #[error("resnapshot required before mutation: sequence gap or invalidation occurred")]
    ResnapshotRequired,
    #[error("serialization error: {0}")]
    Serialization(String),
}

impl From<EventSequenceGap> for IpcFault {
    fn from(gap: EventSequenceGap) -> Self {
        Self::SequenceGap {
            expected_seq: gap.expected_seq,
            observed_seq: gap.observed_seq,
        }
    }
}

/// A transport without adapter-specific diagnostics uses the bridge identity.
impl From<IpcFault> for BackendError {
    fn from(fault: IpcFault) -> Self {
        fault_error("bridge", fault, || Self::UnavailableBackend {
            id: crate::BackendSlug::new("bridge"),
            reason: crate::UnavailableReason::DisplayConnectionFailed,
        })
    }
}

/// Classifies bridge faults. The adapter supplies the identity of the missing peer.
pub fn fault_error(
    context: &'static str,
    fault: IpcFault,
    gone: impl FnOnce() -> BackendError,
) -> BackendError {
    match fault {
        IpcFault::Disconnected => gone(),
        IpcFault::StaleEpoch { .. }
        | IpcFault::SequenceGap { .. }
        | IpcFault::ResnapshotRequired => BackendError::fault(
            crate::BackendOperation::WindowObserve,
            crate::FaultKind::StaleState,
            fault.to_string(),
        ),
        IpcFault::Serialization(detail) => BackendError::malformed(context, detail),
        IpcFault::IncompatibleVersion { .. }
        | IpcFault::FrameTooLarge { .. }
        | IpcFault::PageTooLarge { .. }
        | IpcFault::TooManyPages { .. } => BackendError::malformed(context, fault.to_string()),
    }
}
