// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in KWin Wayland integration adapter and IPC client.
//!
//! # Architecture and Invariants
//!
//! * **Opt-in only**: The user explicitly installs and enables the KWin script.
//! * **The daemon is the D-Bus service**: KWin's script engine only has an outbound `callDBus`,
//!   so the daemon owns `app.tesseratiling.Tessera.KWin` and the script long-polls it with `Hello`, `Poll`
//!   and `Push`. Commands reach the script only as the answer to a parked `Poll`.
//! * **No dynamic code execution**: IPC messages map to a strictly closed enum.
//!   Arbitrary JavaScript string evaluation, shell execution, and filesystem paths are forbidden.
//! * **Fail-closed capability reporting**: While the script is absent or disconnected,
//!   every mutating operation returns [`OperationResult::Unsupported`] with
//!   [`DiagnosticCode::CapabilityUnavailable`]. It never reports [`OperationResult::Applied`].
//! * **Strict frames and limits**: frames are JSON strings of at most 1 MiB
//!   (`1_048_576` bytes), the protocol version is a JSON number, and snapshot inventory pages are
//!   capped at 256 windows. Refusals travel in-band. The `Hello` allows no unknown field; in a
//!   `Push` one is ignored, so the script of a later release is served without it.
//! * **Sequence gap detection**: An event sequence gap drops the event and gates all mutating
//!   operations until a clean re-snapshot succeeds; the next tick reads it.
//! * **Invalidation**: a `SessionInvalidated` the script pushes reaches the app as
//!   [`SessionInvalidation::IntegrationLost`], gates mutations the same way, and is settled by one
//!   `SnapshotReady` once a snapshot was read after it ([`ResyncTracker`]).
//! * **Suspension**: a script silent past the liveness window suspends the session, not fails it:
//!   the tick reports `SessionInvalidated` once, then an `Integration` observation failure and no
//!   snapshot (never an inventory failure, which ends the daemon after a streak), until the
//!   script's own `Hello` timer reconnects and the snapshot is read again.
//! * **Lost bus connection**: the session tick serves the endpoint again, paced by
//!   [`RedialPace`](tessera_backend::link::RedialPace). A name another process took meanwhile is
//!   left with it and tried again later.
//! * **Epoch binding**: every accepted `Hello` opens a new session epoch; a command is stamped
//!   with it, a stale-epoch frame is refused, and a command that timed out is never replayed.
//!
//! [`SessionInvalidation::IntegrationLost`]: tessera_backend::SessionInvalidation::IntegrationLost
//! [`ResyncTracker`]: tessera_backend::ResyncTracker
//! [`OperationResult::Unsupported`]: tessera_backend::operation::OperationResult::Unsupported
//! [`OperationResult::Applied`]: tessera_backend::operation::OperationResult::Applied
//! [`DiagnosticCode::CapabilityUnavailable`]: tessera_backend::operation::DiagnosticCode::CapabilityUnavailable

#![cfg_attr(not(target_os = "linux"), allow(rustdoc::broken_intra_doc_links))]
#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]

pub mod adapter;
pub mod client;
pub mod contracts;
pub mod error;
#[cfg(feature = "test-doubles")]
pub mod fake_script;
mod hotkeys;
mod inspection;
mod keymap;
pub use inspection::WINDOW_MANAGER_NAME;
pub mod install;
pub mod integrity;
mod origin;
pub mod package;
pub mod protocol;
pub mod service;
pub mod session;

pub use adapter::KWinWaylandAdapter;
pub use client::KWinOutputGeometry;
pub use client::{BusBuilder, KWinIpcClient};
pub use error::KWinIpcError;
pub use origin::{
    ExeStat, ExeStatter, OwnerProcessOrigin, PeerOrigin, PeerProcess, PidResolver,
    UnverifiableOrigin,
};
pub use protocol::{
    BUS_NAME, CommandKind, KWinCommand, KWinEvent, KWinResponse, KWinSnapshotPage, OBJECT_PATH,
    Observation, OperationReply, PROTOCOL_VERSION, WindowStateAction,
};
pub use service::{HelloRefusal, HelloRefusalNotice, HelloRefusalSink, Timeouts};
pub use session::KWinSessionDriver;
