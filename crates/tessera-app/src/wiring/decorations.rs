// SPDX-License-Identifier: GPL-3.0-or-later
//! Window decorations: the `window-decorations` policy.
//!
//! The adapter keeps the memento on the window itself; the policy lives
//! here. With `hide-tiled`, a tiled window loses its title bar and border and
//! a floating one keeps them; `keep`, a clean shutdown and turning the
//! preference off give every window its decorations back.
//!
//! The facet is asked only when something changes. A window is asked once
//! when it is first seen, `Hidden` when the policy wants it bare and
//! `Restored` otherwise, which also recovers the windows a crashed session
//! left undecorated, with nothing kept in memory. Restores of one step go to
//! the adapter together ([`DecorationFacet::restore_all`]).
//!
//! The adapter writes, reads the frame extents once and answers `Partial`
//! while the frame is not there yet. The policy keeps such a window as
//! restoring, rereads it on the next inventory and asks again once the frame
//! shows, which finishes the cleanup; a hide answered `Partial` is judged by
//! the inventory like an applied one.
//!
//! [`DecorationFacet::restore_all`]: tessera_backend::DecorationFacet::restore_all

use super::*;
use tessera_backend::{
    DecorationOutcome, DecorationRefusal, Decorations, FrameExtents, OperationResult,
};
use tessera_core::natural_size::{Want, decoration_want, is_away};
use tessera_core::observed::Window;
use tessera_core::timing::{EXIT_RESTORE_POLL, HIDE_SETTLE, decoration_retry_backoff as backoff};
use tessera_settings::WindowDecorations;
use tessera_ui::preferences::{DecorationsSupport, window_code};

/// Logs a failed restore, except for a window that is already gone.
fn warn_restore_failed<T>(window: WindowId, result: Result<T, BackendError>, message: &str) {
    if let Err(error) = result
        && let OpFailure::Fatal(error) = OpFailure::from(error)
    {
        tracing::warn!(window = window.raw(), %error, "{}", message);
    }
}

const LOG_DECORATIONS_CHANGE_FAILED: &str = "log-warning-decorations-change-failed";
const LOG_DECORATIONS_RESTORE_FORGOTTEN_FAILED: &str =
    "log-warning-decorations-restore-forgotten-failed";
const LOG_DECORATIONS_RELEASE_FAILED: &str = "log-warning-decorations-release-failed";
const LOG_DECORATIONS_HOLD_FRAMES_SNAPSHOT_FAILED: &str =
    "log-warning-decorations-hold-frames-snapshot-failed";
const LOG_DECORATIONS_HOLD_FRAMES_RECONCILE_FAILED: &str =
    "log-warning-decorations-hold-frames-reconcile-failed";
const LOG_DECORATIONS_FULLSCREEN_UNFINISHED_AT_EXIT: &str =
    "log-warning-decorations-fullscreen-unfinished-at-exit";
const LOG_DECORATIONS_RESTORE_FAILED: &str = "log-warning-decorations-restore-failed";
const LOG_DECORATIONS_RESTORE_NO_FRAME: &str = "log-warning-decorations-restore-no-frame";

/// The catalog id that says why tiled windows keep their decorations.
pub(super) const fn decoration_refusal_id(reason: DecorationRefusal) -> &'static str {
    match reason {
        DecorationRefusal::ClientSide => "ui-decorations-refused-client-side",
        DecorationRefusal::Fullscreen => "ui-decorations-refused-fullscreen",
        DecorationRefusal::Shaped => "ui-decorations-refused-shaped",
        DecorationRefusal::WindowType => "ui-decorations-refused-window-type",
    }
}

mod apply;
mod policy;
mod restore;
mod state;
#[cfg(test)]
mod tests;
pub(super) use policy::DecorationPolicy;
