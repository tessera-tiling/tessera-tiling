// SPDX-License-Identifier: Elastic-2.0
//! Sandboxed custom-layout execution.
//!
//! The application never runs custom JavaScript in-process. [`CustomLayoutService`]
//! keeps a `tessera-layout-worker` sidecar alive over a length-prefixed JSON
//! pipe; the sidecar owns QuickJS and enforces the wall-clock, heap, and stack
//! limits. A worker that misses its deadline is killed and replaced before the
//! next evaluation, so a runaway layout cannot wedge the X11/UI loop.
//!
//! The wire contract lives in [`tessera_protocol`] and deliberately carries no
//! `tessera-core` types. [`placements`] is the only mapping boundary: it turns
//! validated JSON assignments into typed [`Placement`](tessera_core::layout::Placement) values.

#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![deny(unsafe_code)]

mod client;
#[cfg(feature = "sidecar")]
pub mod engine;
mod evaluator;
pub mod geometry;
#[cfg(all(feature = "sidecar", any(target_os = "linux", target_os = "macos")))]
pub mod hardening;
mod mapping;

use std::time::Duration;

pub use client::{CustomLayoutService, worker_command};
pub use evaluator::{LayoutEvaluator, UnavailableEvaluator};
pub use mapping::{ValidatedResponse, placements};

/// Why the worker refuses to evaluate custom scripts.
#[cfg(feature = "sidecar")]
#[derive(Debug, thiserror::Error)]
pub enum SandboxRefusal {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    #[error(transparent)]
    Hardening(#[from] hardening::HardeningError),
}

/// Establish the process sandbox before creating threads or reading requests.
#[cfg(feature = "sidecar")]
pub fn apply_sandbox() -> Result<(), SandboxRefusal> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        hardening::apply().map_err(|error| {
            tracing::error!(%error, "layout worker sandbox unavailable; refusing custom scripts");
            SandboxRefusal::Hardening(error)
        })?;
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        Ok(())
    }
}

/// Environment variable that overrides the sidecar path in a debug build; a
/// release build ignores it.
pub const WORKER_PROGRAM_ENV: &str = "TESSERA_LAYOUT_WORKER";

/// Maximum accepted custom-layout source size in bytes (1 MiB).
///
/// Enforced by the worker engine and, before the source is read, by the daemon.
pub const MAX_SOURCE_BYTES: usize = 1024 * 1024;

/// Typed failures surfaced to the application.
#[derive(Debug, thiserror::Error)]
pub enum CustomLayoutError {
    #[error("layout worker protocol mismatch: expected {expected}, got {actual}")]
    ProtocolVersion { expected: u16, actual: u16 },
    #[error("invalid layout request: {0}")]
    InvalidRequest(String),
    #[error("layout worker transport failed: {0}")]
    Transport(String),
    #[error("{}", format_deadline(*deadline))]
    DeadlineExceeded { deadline: Duration },
    #[error("custom layout failed: {message}")]
    Js { message: String },
    #[error("invalid geometry for window `{window}`: {detail}")]
    InvalidGeometry { window: String, detail: String },
    #[error("layout worker failed: {0}")]
    WorkerFailed(String),
    #[error("unsupported layout feature: {0}")]
    Unsupported(String),
    #[error("worker sandbox unavailable: {0}")]
    SandboxUnavailable(String),
}

fn format_deadline(deadline: Duration) -> String {
    if deadline.is_zero() {
        "layout worker was given no execution time".to_owned()
    } else {
        format!("layout worker exceeded {deadline:?}")
    }
}

/// `diagnostic` without hostile control or bidi characters, cut to 240
/// characters and marked with `…` when longer.
///
/// The text is one a layout script controls and the daemon renders verbatim
/// (the HUD, the notifications, the log). The worker cuts its own error
/// frames with it and the app cuts what it renders; the character filter is
/// `tessera_core::text`, shared with the window strings.
pub fn sanitize_diagnostic(diagnostic: &str) -> String {
    tessera_core::text::sanitize_text(diagnostic, 240)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diagnostic_is_cut_at_240_characters() {
        assert_eq!(
            sanitize_diagnostic(&"x".repeat(1000)),
            format!("{}…", "x".repeat(240))
        );
    }

    #[test]
    fn a_zero_deadline_reports_missing_time_not_an_overrun() {
        let zero = CustomLayoutError::DeadlineExceeded {
            deadline: Duration::ZERO,
        }
        .to_string();
        assert_eq!(zero, "layout worker was given no execution time");
        assert!(!zero.contains("exceeded"));

        let timed = CustomLayoutError::DeadlineExceeded {
            deadline: Duration::from_millis(250),
        }
        .to_string();
        assert_eq!(timed, "layout worker exceeded 250ms");
    }
}
