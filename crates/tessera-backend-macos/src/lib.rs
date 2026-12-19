// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS Accessibility (AX) adapter for Tessera.
//!
//! Provides observation and window placement via the public macOS Accessibility API
//! conditioned on Transparency, Consent, and Control (TCC) trust.
//!
//! # Architecture and Invariants
//! - **Public APIs only:** No private `CGS*` / SkyLight CoreGraphics SPI is used.
//! - **TCC Enforcement:** Without Accessibility permissions (`AXIsProcessTrusted`),
//!   all window mutation requests are denied (`Denied(PermissionRequired)`) and perform
//!   zero writes.
//! - **Runtime Revalidation:** TCC trust is revalidated before every mutation. When revoked,
//!   session capabilities are invalidated at runtime and the displays cache is cleared.
//! - **Pre-write Settability Check:** Attributes are checked via `AXUIElementIsAttributeSettable`
//!   before any write. An attribute without a supported mutator returns `Ok(OperationResult::Unsupported)`
//!   (never an invented permission denial and never a raw error).
//! - **Reread check:** Mutating geometry returns `OperationResult::Applied` only after
//!   an AX reread confirms the frame; if the reread diverges (e.g. window clamped by min/max constraints),
//!   `OperationResult::Partial` is returned.
//! - **Spaces Honesty:** macOS does not provide a public Spaces API; Spaces operations
//!   (`WorkspaceEnumerate`, `WorkspaceObserve`, `WorkspaceActivate`, `WindowWorkspaceMove`)
//!   consistently report `Unavailable` in capabilities and return `None` from the session.

// Unsafe FFI lives in macOS-only client::system, client::hotkey, and client::keyboard modules.
#![deny(unsafe_code)]
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![cfg_attr(not(test), deny(clippy::disallowed_macros))]

pub mod adapter;
pub mod client;
pub mod contracts;
pub mod error;
pub mod hotkeys;
#[cfg(feature = "test-doubles")]
pub mod mock;
// The macOS client owns the AX elements; this module owns the id bookkeeping
// and the merge rule, and it is exercised by host tests.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod registry;
pub mod session;

pub use adapter::MacOsAxFactory;
pub use client::{
    AxAttribute, AxClient, AxDisplaySnapshot, AxNotification, AxObservation, AxSink, AxWindowKind,
    AxWindowSnapshot, AxWindowState, PickSink,
};
#[cfg(target_os = "macos")]
pub use client::{SystemAxClient, accessibility_trusted, executable_path};
pub use error::AxError;
pub use session::MacOsAxSession;
