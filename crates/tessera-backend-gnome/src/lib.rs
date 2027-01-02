// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in GNOME Shell Wayland integration adapter and IPC client.
//!
//! # Architecture and Invariants
//!
//! * **Opt-in only**: The user explicitly installs and enables the extension.
//! * **No dynamic code execution**: IPC messages map to a strictly closed enum.
//!   Arbitrary JavaScript string evaluation, shell execution, and filesystem paths are forbidden.
//! * **Fail-closed capability reporting**: While the extension is absent or disconnected,
//!   every mutating operation returns `OperationResult::Unsupported` with
//!   `DiagnosticCode::CapabilityUnavailable`. It never reports `OperationResult::Applied`.
//! * **Authentication & Limits**: Peer UID must match current process UID (`SO_PEERCRED`).
//!   That proves only that the peer runs as the same user, not which executable it is: any
//!   process of that user passes (same-user trust boundary). Frame sizes must not exceed
//!   1 MiB (`1_048_576` bytes), and snapshot inventory pages are capped at 256 windows.
//! * **Sequence gap detection**: An event sequence gap drops the event and gates all mutating
//!   operations until a clean re-snapshot succeeds; the next tick reads it.
//! * **Invalidation**: a `SessionInvalidated` the extension pushes reaches the app as
//!   `SessionInvalidation::IntegrationLost`, gates mutations the same way, and is settled by one
//!   `SnapshotReady` once a snapshot was read after it (`ResyncTracker`).
//! * **Epoch binding**: Reconnection increments the session epoch; replay of stale-epoch
//!   mutations is rejected.
//! * **Reconnection**: with a `connector::Redialer` the driver survives a lost extension (Shell
//!   restart, extension disabled and enabled again). Its tick reports `SessionInvalidated`
//!   (`IntegrationLost`) once, then an `ObservationStage::Integration` failure and no snapshot
//!   until a paced dial (doubling to a cap, never giving up) reaches the extension under its new
//!   epoch; the snapshot is then read again and `SnapshotReady` releases the app. Meanwhile every
//!   operation stays unsupported and no window of the old session is reported.

//! * **Single-owner IPC reader**: A dedicated background thread owns socket reads for each
//!   connection, pushes decoded events into the client and wakes the session driver's stable
//!   wake pipe. Dropping the connection shuts down the socket and joins the thread.

#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]

pub mod adapter;
pub mod client;
pub mod connector;
pub mod contracts;
#[cfg(feature = "test-doubles")]
#[allow(
    clippy::disallowed_methods,
    clippy::disallowed_macros,
    reason = "the live-session helpers read the environment the test harness sets and print to its log"
)]
pub mod doubles {
    //! Doubles of the GNOME Shell extension: a fake shell that speaks the extension protocol over
    //! a Unix socket, scripted peers and the live-session helper that runs a nested shell.

    pub mod dto;
    pub mod fake_shell;
    pub mod gnome_live;
    pub mod gnome_pointer;
    pub mod indicator_shell;
    pub mod peer;
    pub mod shell_process;
    pub mod transport;
}
pub mod error;
pub mod extension;
pub mod hotkeys;
pub mod indicator;
pub mod inspection;
pub mod integrity;
pub mod protocol;
pub mod reads;
pub mod session;
pub mod transport;

pub use adapter::GnomeWaylandAdapter;
pub use client::GnomeIpcClient;
pub use error::GnomeIpcError;
pub use extension::GnomeExtension;
pub use integrity::{ExtensionIntegrity, IntegrityFault};
pub use protocol::{
    CommandKind, GnomeCommand, GnomeEvent, GnomeResponse, GnomeSnapshotPage, HandshakePayload,
    HandshakeRole, Observation, OperationReply, PROTOCOL_VERSION, WindowStateAction,
};
pub use session::GnomeSessionDriver;
pub use transport::{PeerCredentials, UnixTransport};
