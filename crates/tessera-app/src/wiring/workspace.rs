// SPDX-License-Identifier: GPL-3.0-or-later
//! The workspace side of the session: the assignment rules that send a new window
//! to a workspace, and the scheduled return after a throw.

use tessera_backend::{BackendOperation, OperationResult};
use tessera_core::workspace::{PendingReturn, ReturnEffect, ReturnInput, ReturnOutcome, step};

use crate::runtime::hud_controller::report;
use crate::wiring::*;

pub(in crate::wiring) mod assignments;

impl App {
    /// Schedules the return to the source space of a throw.
    ///
    /// The core states the delay, the space to come back to and the space the
    /// user waits on; the session owns the clock. A newer throw replaces an
    /// older pending return, so only the last throw decides where the user
    /// ends up.
    pub(in crate::wiring) fn schedule_workspace_return(
        &mut self,
        workspace: CoreWorkspaceId,
        waiting_on: CoreWorkspaceId,
        delay: Duration,
    ) {
        self.pending_workspace_return = Some(PendingReturn::new(
            workspace,
            waiting_on,
            self.clock.now() + delay,
        ));
    }

    /// Brings the user back to the source space when the return is due.
    ///
    /// The return waits for the destination space: when the user left it on
    /// their own, the throw does not drag them back and the return is dropped.
    /// A refusal (the backend does not offer the operation, or declines it) is
    /// that operation's answer, not the session's failure: it is reported once
    /// and dropped, and the tick goes on. A backend failure is the session's
    /// failure: it is returned for the tick to collect after it drained its
    /// events, and the return is tried again, a bounded number of times.
    pub(in crate::wiring) fn run_pending_workspace_return(&mut self) -> Option<AppError> {
        let pending = self.pending_workspace_return?;
        let active = self
            .backend
            .workspace_enumeration()
            .and_then(|facet| facet.active())
            .ok()
            .map(|workspace| CoreWorkspaceId::new(workspace.raw()))?;
        let now = self.clock.now();
        let (left, effect) = step(
            pending,
            ReturnInput {
                now,
                active,
                outcome: None,
            },
        );
        self.pending_workspace_return = left;
        let Some(ReturnEffect::Activate(workspace)) = effect else {
            return None;
        };
        let activated = self
            .backend
            .workspace_activation()
            .and_then(|facet| facet.activate(BackendWorkspaceId::new(workspace.raw())));
        let refusal = refused(&activated);
        let applied = crate::wiring::effects::applied_or_unsupported(
            activated,
            BackendOperation::WorkspaceActivate,
        );
        let outcome = match (&applied, refusal) {
            (Ok(()), _) => ReturnOutcome::Activated,
            (Err(_), true) => ReturnOutcome::Refused,
            (Err(_), false) => ReturnOutcome::Failed,
        };
        let (left, effect) = step(
            pending,
            ReturnInput {
                now,
                active,
                outcome: Some(outcome),
            },
        );
        self.pending_workspace_return = left;
        let error = applied.err()?.into_app_error();
        match effect {
            Some(ReturnEffect::Report) => {
                // The backend answered and did not apply the change: asking
                // again answers the same. Report it once and drop it.
                report(&self.localizer, &error);
                self.push_feedback(error.notice(&self.localizer));
                None
            }
            // The backend failed to answer: the tick reports it, after it
            // drained its events.
            _ => Some(error),
        }
    }
}

/// Whether the backend refused the operation instead of failing.
///
/// A refusal is the backend's answer: it does not offer the operation, or it
/// declined it. Only a backend that failed is the session's failure, and only
/// that one ends the tick.
fn refused<T>(activated: &Result<OperationResult<T>, BackendError>) -> bool {
    match activated {
        Ok(
            OperationResult::Unsupported { .. }
            | OperationResult::Denied { .. }
            | OperationResult::PendingConfirmation { .. },
        ) => true,
        // The operation does not exist in this session, so the adapter cannot
        // carry it out, whatever it is asked for.
        Err(
            BackendError::UnsupportedOperation { .. }
            | BackendError::UnavailableBackend {
                reason: tessera_backend::UnavailableReason::MissingRequiredOperation { .. },
                ..
            }
            | BackendError::CapabilityUnavailable { .. }
            | BackendError::PermissionRequired { .. },
        ) => true,
        Ok(_) | Err(_) => false,
    }
}
