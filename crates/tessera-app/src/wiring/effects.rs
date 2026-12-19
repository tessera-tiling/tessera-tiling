// SPDX-License-Identifier: GPL-3.0-or-later
//! Effect execution: the queue the reducer fills and the backend facets
//! carry out.
//!
//! The core states what must happen; this module decides how. Every effect
//! reaches the window manager through a backend facet, and a facet that
//! cannot perform one reports an explicit failure instead of a silent
//! success.

use super::*;
use crate::runtime::hud_controller::report;
use crate::wiring::frame_conciliation::trace::RelayoutCause;
use tessera_backend::{BackendOperation, OperationResult};
use tessera_core::text::{WINDOW_LABEL_MAX_CHARS, sanitize_text};
use tessera_ui::preferences::{rect_code, window_code};
const LOG_EFFECTS_TRANSIENT_TILING_FAILED: &str = "log-warning-effects-transient-tiling-failed";
const LOG_EFFECTS_CORRECTION_SKIPPED: &str = "log-debug-effects-correction-skipped";
const LOG_EFFECTS_PENDING_CONFIRMATION: &str = "log-debug-effects-pending-confirmation";

/// Reports a frame order the backend delivered but has not yet shown in the
/// inventory, so the pending state is visible before any give-up.
fn log_pending_confirmation(localizer: &tessera_i18n::Localizer, window: WindowId, frame: Rect) {
    tracing::debug!(
        window = window.raw(),
        requested = %frame_conciliation::trace::Geo(frame),
        "{}",
        localizer.text(LOG_EFFECTS_PENDING_CONFIRMATION)
    );
}

impl App {}

/// An effect the selected backend has no facet for.
pub(super) fn unsupported_effect(effect: &str) -> AppError {
    AppError::with_detail(message_ids::BACKEND_UNSUPPORTED, effect)
}

/// An effect must land: an applied observation counts, and so does a partial
/// one the backend delivered but could not yet confirm; an explicit
/// unsupported or refused answer becomes the adapter's own failure. A refusal
/// or an unconfirmed request is worded through the catalog by its diagnostic
/// code, never by backend prose.
pub(super) fn applied_or_unsupported<T>(
    result: Result<OperationResult<T>, BackendError>,
    operation: BackendOperation,
) -> Result<(), EffectFailure> {
    match result.map_err(effect_backend_error)? {
        OperationResult::Applied { .. } | OperationResult::Partial { .. } => Ok(()),
        OperationResult::Unsupported { reason } => Err(effect_backend_error(
            tessera_backend::unsupported_operation(
                operation,
                tessera_backend::UnsupportedReason::NotApplied { reason },
            ),
        )),
        OperationResult::Denied { reason } => {
            Err(EffectFailure::Fatal(denied_error(operation, reason)))
        }
        OperationResult::PendingConfirmation { .. } => {
            Err(EffectFailure::Fatal(AppError::with_detail(
                AppError::operation_diagnostic_message_id(
                    tessera_backend::DiagnosticCode::ConfirmationTimeout,
                ),
                operation.as_str(),
            )))
        }
    }
}

fn denied_error(operation: BackendOperation, reason: tessera_backend::DiagnosticCode) -> AppError {
    AppError::with_detail(
        AppError::operation_diagnostic_message_id(reason),
        operation.as_str(),
    )
}

impl App {}

mod conciliation;
mod execute;
pub(in crate::wiring) mod geometry;
#[cfg(test)]
mod tests;
