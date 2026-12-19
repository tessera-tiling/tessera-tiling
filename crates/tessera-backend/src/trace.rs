// SPDX-License-Identifier: GPL-3.0-or-later
//! The one logging contract of every backend.
//!
//! Target `tessera::backend::<slug>`; operation spans carry `operation_id`, `epoch` and
//! `stage` (reusing [`OperationId`] and [`TraceStage`]). Level policy: `warn` for a lost
//! integration or a refused handshake, `debug` for per-event detail, `info` only for a
//! one-off recovery, never per tick. Backends emit through these helpers only, so they
//! cannot pick a target or a level (`println!`/`eprintln!` are denied by clippy).

use crate::operation::{OperationId, TraceStage};
use crate::registry::BackendSlug;
use std::fmt::Display;
use tracing::Span;

/// Target of a backend whose slug is not listed in [`target`].
pub const TARGET: &str = "tessera::backend";

/// Runs `$body` with `$target` bound to the constant target of `$slug`; tracing needs a
/// constant target, so the known slugs are listed once here.
macro_rules! with_target {
    ($slug:expr, |$target:ident| $body:expr) => {
        match $slug.as_str() {
            "xfwm4" => {
                const $target: &str = "tessera::backend::xfwm4";
                $body
            }
            "kwin_wayland" => {
                const $target: &str = "tessera::backend::kwin_wayland";
                $body
            }
            "gnome_wayland" => {
                const $target: &str = "tessera::backend::gnome_wayland";
                $body
            }
            "macos" => {
                const $target: &str = "tessera::backend::macos";
                $body
            }
            "windows" => {
                const $target: &str = "tessera::backend::windows";
                $body
            }
            _ => {
                const $target: &str = TARGET;
                $body
            }
        }
    };
}

/// The target a backend's records carry.
#[must_use]
pub fn target(slug: BackendSlug) -> &'static str {
    with_target!(slug, |T| T)
}

/// A span of one operation stage, with the mandatory fields.
#[must_use]
pub fn backend_span(
    slug: BackendSlug,
    operation_id: OperationId,
    epoch: u64,
    stage: TraceStage,
) -> Span {
    with_target!(slug, |T| tracing::debug_span!(
        target: T,
        "operation",
        operation_id = operation_id.0,
        epoch,
        stage = %stage
    ))
}

/// The integration with the platform was lost: the session degrades (`warn`).
pub fn log_lost_integration(slug: BackendSlug, detail: &dyn Display) {
    with_target!(slug, |T| tracing::warn!(target: T, "{detail}"));
}

/// The platform or a peer refused the handshake or an operation (`warn`).
pub fn log_handshake_refused(slug: BackendSlug, detail: &dyn Display) {
    with_target!(slug, |T| tracing::warn!(target: T, "{detail}"));
}

/// Per-event detail (`debug`).
pub fn log_event_detail(slug: BackendSlug, detail: &dyn Display) {
    with_target!(slug, |T| tracing::debug!(target: T, "{detail}"));
}

/// A lost integration came back (`info`, once per recovery).
pub fn log_integration_restored(slug: BackendSlug, detail: &dyn Display) {
    with_target!(slug, |T| tracing::info!(target: T, "{detail}"));
}
