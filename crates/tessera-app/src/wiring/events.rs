// SPDX-License-Identifier: GPL-3.0-or-later
//! Backend event reconciliation and the related session updates.

use super::*;
use crate::runtime::hud_controller::report_shortcut_collisions;
use crate::wiring::frame_conciliation::trace::RelayoutCause;
use tessera_backend::events::drop_hold::HeldDrop;
use tessera_backend::{DropTarget, SessionInvalidation};
use tessera_core::geometry::Point;
use tessera_core::timing::NATIVE_TILE_SETTLE;
const LOG_EVENTS_SHORTCUT_NAMES_NO_COMMAND: &str = "log-warning-events-shortcut-names-no-command";
const LOG_EVENTS_SHORTCUT_REREGISTER_FAILED: &str = "log-warning-events-shortcut-reregister-failed";
const LOG_EVENTS_SESSION_INVALIDATED: &str = "log-warning-events-session-invalidated";
const LOG_EVENTS_MOUSE_RESIZE_FAILED: &str = "log-warning-events-mouse-resize-failed";
const LOG_EVENTS_PERMISSION_REVOKED: &str = "log-warning-events-permission-revoked";
const LOG_EVENTS_PERMISSION_GRANTED: &str = "log-info-events-permission-granted";
const LOG_EVENTS_IGNORED_STALE_SHORTCUT_EVENT: &str =
    "log-debug-events-ignored-stale-shortcut-event";
const LOG_EVENTS_IGNORED_STALE_GEOMETRY_OUTCOME: &str =
    "log-debug-events-ignored-stale-geometry-outcome";
const LOG_EVENTS_IGNORED_FOCUS_FOR_VANISHED_WINDOW: &str =
    "log-debug-events-ignored-focus-for-vanished-window";
const LOG_EVENTS_POINTER_RESIZE_RECEIVED: &str = "log-debug-events-pointer-resize-received";
const LOG_EVENTS_POINTER_RESIZE_IGNORED: &str = "log-debug-events-pointer-resize-ignored";
const LOG_EVENTS_POINTER_RESIZE_APPLIED: &str = "log-debug-events-pointer-resize-applied";
const LOG_EVENTS_POINTER_RESIZE_RATIO: &str = "log-debug-events-pointer-resize-ratio";
const LOG_EVENTS_POINTER_RESIZE_KEPT: &str = "log-debug-events-pointer-resize-kept";

mod drop;
#[cfg(test)]
mod drop_owed;
mod reconcile;
#[cfg(test)]
mod tests;
