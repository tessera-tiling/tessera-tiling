// SPDX-License-Identifier: GPL-3.0-or-later
//! The mutation transport a bridge client implements, and the judging every bridge shares.
//!
//! A client only carries a [`BridgeCommand`] to its peer and hands back what the peer answered
//! and signalled. Geometry settles in the session ledger. Other mutations settle from the
//! reply or the peer's state signals.

use std::cell::RefCell;
use std::sync::Arc;
use std::time::Instant;
use tessera_backend::{BackendError, IpcFault};

use tessera_backend::confirm::{
    FrameReader, FrameReply, FrameTransport, ObservedFrame, confirm_replied_state,
};
use tessera_backend::facets::{
    DecorationOutcome, Decorations, FocusOutcome, RequestStatus, WindowStateOutcome,
    WindowStickyOutcome, WindowWorkspaceMoveOutcome, WorkspaceActivationOutcome,
};
use tessera_backend::operation::{Clock, DiagnosticCode};
use tessera_backend::timing::BackendTimings;
use tessera_backend::{OperationId, OperationResult, Unanswered, WindowId};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;

use crate::session::CompositorBridgeClient;
use crate::{Observation, OperationReply};

/// Mutating command sent over a compositor bridge transport.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BridgeCommand {
    Focus {
        window: WindowId,
    },
    ActivateWorkspace {
        workspace: WorkspaceId,
    },
    MoveToWorkspace {
        window: WindowId,
        workspace: WorkspaceId,
    },
    SetSticky {
        window: WindowId,
        sticky: bool,
    },
    SetMaximized {
        window: WindowId,
        maximized: bool,
    },
    SetFullscreen {
        window: WindowId,
        fullscreen: bool,
    },
    Minimize {
        window: WindowId,
    },
    SetGeometry {
        window: WindowId,
        target: Rect,
    },
    SetDecorations {
        window: WindowId,
        decorations: Decorations,
    },
}

/// A change the peer reported on its own after a command, in core ids.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BridgeSignal {
    /// The frame of `window` changed.
    Frame { window: WindowId, frame: Rect },
    /// A state the peer observed, as a command reply would carry it.
    State(Observation),
}

/// The client half of a compositor bridge mutation: it carries commands and signals, and never
/// judges them.
pub trait BridgeMutationTransport: CompositorBridgeClient {
    /// Sends `command` for `epoch` and `operation_id` and returns the script's reply, or why
    /// none came. The client listens for the command's signals before it sends and keeps
    /// listening until [`Self::end_watch`].
    fn send_command(
        &mut self,
        epoch: u64,
        operation_id: OperationId,
        command: BridgeCommand,
    ) -> Result<Result<OperationReply, Unanswered>, Self::Error>;

    /// The next signal of the command being judged, or `None` once `until` passed without one
    /// or the peer is gone.
    fn next_signal(&mut self, until: Instant) -> Option<BridgeSignal>;

    /// Stops listening for the signals of the command just judged.
    fn end_watch(&mut self) {}

    /// The diagnostic a peer's denial reason stands for.
    fn denial_code(&self, reason: &str) -> DiagnosticCode;

    /// The clock signals are timed and results are stamped with.
    fn clock(&self) -> Arc<dyn Clock>;

    /// The settle budgets of this peer.
    fn timings(&self) -> BackendTimings {
        BackendTimings::DEFAULT
    }

    /// The last frame the peer reported for `window`.
    fn previous_frame(&self, window: WindowId) -> Option<Rect>;

    /// Records the frame the peer reported for `window`.
    fn record_frame(&mut self, window: WindowId, frame: Rect);
}

/// Judges a reply that is not the observation the command needs: [`Unanswered`] decides the
/// result, and a peer error is a serialization fault.
pub fn not_applied<T>(
    reply: OperationReply,
    denial_code: impl FnOnce(&str) -> DiagnosticCode,
) -> Result<OperationResult<T>, IpcFault> {
    let verdict = match reply {
        OperationReply::Applied { .. } | OperationReply::AppliedState { .. } => {
            Unanswered::OtherObservation
        }
        OperationReply::Denied { reason, .. } => Unanswered::Refused(denial_code(&reason)),
        OperationReply::Unsupported { .. } => Unanswered::Unavailable,
        OperationReply::Error { message, .. } => return Err(IpcFault::Serialization(message)),
    };
    Ok(verdict.into_result())
}

/// The frame transport sends only as far as the immediate peer reply. The session ledger
/// settles geometry on later ticks through the reader, without another native request.
pub(crate) struct FrameIo<'a, C> {
    pub client: RefCell<&'a mut C>,
    pub clock: &'a dyn Clock,
    pub epoch: u64,
    pub next_operation: &'a dyn Fn() -> OperationId,
}

impl<C: BridgeMutationTransport> FrameTransport for FrameIo<'_, C> {
    fn send(&self, window: WindowId, target: Rect) -> Result<FrameReply, BackendError> {
        let mut client = self.client.borrow_mut();
        let reply = client.send_command(
            self.epoch,
            (self.next_operation)(),
            BridgeCommand::SetGeometry { window, target },
        );
        client.end_watch();
        let reply = reply.map_err(|error| -> BackendError { error.into() })?;
        decode_frame_reply(&**client, reply, self.clock.now())
            .map(|reply| {
                if let FrameReply::Accepted {
                    frame: Some(frame), ..
                } = reply
                {
                    client.record_frame(window, frame);
                }
                reply
            })
            .map_err(Into::into)
    }
}

impl<C: BridgeMutationTransport> FrameReader for FrameIo<'_, C> {
    fn read(&self, window: WindowId) -> Result<Option<ObservedFrame>, BackendError> {
        Ok(self
            .client
            .borrow()
            .previous_frame(window)
            .map(|frame| ObservedFrame {
                frame,
                extents: None,
            }))
    }
}

fn decode_frame_reply<C: BridgeMutationTransport>(
    client: &C,
    reply: Result<OperationReply, Unanswered>,
    at: Instant,
) -> Result<FrameReply, C::Error> {
    let why = match reply {
        Err(why) => why,
        Ok(OperationReply::Applied { observed_frame, .. }) => {
            return Ok(FrameReply::Accepted {
                frame: observed_frame.and_then(|frame| frame.to_rect()),
                at,
            });
        }
        Ok(OperationReply::AppliedState { .. }) => Unanswered::OtherObservation,
        Ok(OperationReply::Denied { reason, .. }) => {
            Unanswered::Refused(client.denial_code(&reason))
        }
        Ok(OperationReply::Unsupported { .. }) => Unanswered::Unavailable,
        Ok(OperationReply::Error { message, .. }) => {
            return Err(C::Error::from(IpcFault::Serialization(message)));
        }
    };
    Ok(FrameReply::Unanswered(why))
}

#[cfg(feature = "test-doubles")]
pub mod test_doubles;

/// Sends a state command and settles it: the reply confirms it, or a later signal does.
fn submit_state<C: BridgeMutationTransport, T>(
    client: &mut C,
    epoch: u64,
    operation_id: OperationId,
    command: BridgeCommand,
    confirm: impl FnMut(&Observation, bool) -> Option<T>,
) -> Result<OperationResult<T>, C::Error> {
    let result = match client.send_command(epoch, operation_id, command) {
        Err(error) => Err(error),
        Ok(Err(unanswered)) => Ok(unanswered.into_result()),
        Ok(Ok(OperationReply::AppliedState {
            observed,
            unchanged,
            ..
        })) => {
            let clock = client.clock();
            let budget = client.timings().settle;
            Ok(confirm_replied_state(
                &*clock,
                budget,
                &observed,
                unchanged,
                |until| loop {
                    if let BridgeSignal::State(observation) = client.next_signal(until)? {
                        return Some(observation);
                    }
                },
                confirm,
            ))
        }
        Ok(Ok(other)) => {
            not_applied(other, |reason| client.denial_code(reason)).map_err(C::Error::from)
        }
    };
    client.end_watch();
    result
}

const fn status(unchanged: bool) -> RequestStatus {
    if unchanged {
        RequestStatus::NoOp
    } else {
        RequestStatus::Executed
    }
}

/// Focuses `window`; applied once the peer shows it as the active window.
pub fn submit_focus<C: BridgeMutationTransport>(
    client: &mut C,
    epoch: u64,
    op: OperationId,
    window: WindowId,
) -> Result<OperationResult<FocusOutcome>, C::Error> {
    submit_state(
        client,
        epoch,
        op,
        BridgeCommand::Focus { window },
        |observed, unchanged| {
            let Observation::Focus { window_id } = *observed else {
                return None;
            };
            FocusOutcome::confirm(window, window_id, unchanged)
        },
    )
}

/// Makes `workspace` current; applied once the peer shows it current.
pub fn submit_activate_workspace<C: BridgeMutationTransport>(
    client: &mut C,
    epoch: u64,
    op: OperationId,
    workspace: WorkspaceId,
) -> Result<OperationResult<WorkspaceActivationOutcome>, C::Error> {
    let command = BridgeCommand::ActivateWorkspace { workspace };
    submit_state(client, epoch, op, command, |observed, unchanged| {
        let Observation::Workspace { workspace_id } = *observed else {
            return None;
        };
        WorkspaceActivationOutcome::confirm(workspace, workspace_id, !unchanged)
    })
}

/// Puts `window` on `workspace` only; applied once the peer shows exactly that workspace.
pub fn submit_move_to_workspace<C: BridgeMutationTransport>(
    client: &mut C,
    epoch: u64,
    op: OperationId,
    window: WindowId,
    workspace: WorkspaceId,
) -> Result<OperationResult<WindowWorkspaceMoveOutcome>, C::Error> {
    let command = BridgeCommand::MoveToWorkspace { window, workspace };
    submit_state(client, epoch, op, command, |observed, unchanged| {
        let Observation::WindowWorkspaces { workspace_ids } = observed else {
            return None;
        };
        WindowWorkspaceMoveOutcome::confirm(window, workspace, workspace_ids, !unchanged)
    })
}

/// Pins or unpins `window` on every workspace; applied once the peer shows that state.
pub fn submit_sticky<C: BridgeMutationTransport>(
    client: &mut C,
    epoch: u64,
    op: OperationId,
    window: WindowId,
    sticky: bool,
) -> Result<OperationResult<WindowStickyOutcome>, C::Error> {
    let command = BridgeCommand::SetSticky { window, sticky };
    submit_state(client, epoch, op, command, |observed, unchanged| {
        let Observation::Sticky { on_all_workspaces } = *observed else {
            return None;
        };
        WindowStickyOutcome::confirm(window, sticky, on_all_workspaces, !unchanged)
    })
}

/// Maximizes or restores `window`; applied once the peer shows that state.
pub fn submit_maximize<C: BridgeMutationTransport>(
    client: &mut C,
    epoch: u64,
    op: OperationId,
    window: WindowId,
    maximized: bool,
) -> Result<OperationResult<WindowStateOutcome>, C::Error> {
    let command = BridgeCommand::SetMaximized { window, maximized };
    submit_state(client, epoch, op, command, |observed, unchanged| {
        let Observation::WindowState {
            maximized: seen, ..
        } = *observed
        else {
            return None;
        };
        (seen == maximized).then_some(WindowStateOutcome {
            window,
            status: status(unchanged),
        })
    })
}

/// Minimizes `window`; applied once the peer shows it minimized.
pub fn submit_minimize<C: BridgeMutationTransport>(
    client: &mut C,
    epoch: u64,
    op: OperationId,
    window: WindowId,
) -> Result<OperationResult<WindowStateOutcome>, C::Error> {
    submit_state(
        client,
        epoch,
        op,
        BridgeCommand::Minimize { window },
        |observed, unchanged| {
            let Observation::WindowState { minimized, .. } = *observed else {
                return None;
            };
            minimized.then_some(WindowStateOutcome {
                window,
                status: status(unchanged),
            })
        },
    )
}

/// Enters or leaves fullscreen; applied once the peer shows that mode.
pub fn submit_fullscreen<C: BridgeMutationTransport>(
    client: &mut C,
    epoch: u64,
    op: OperationId,
    window: WindowId,
    fullscreen: bool,
) -> Result<OperationResult<WindowStateOutcome>, C::Error> {
    let command = BridgeCommand::SetFullscreen { window, fullscreen };
    submit_state(client, epoch, op, command, |observed, unchanged| {
        let Observation::Fullscreen { fullscreen: seen } = *observed else {
            return None;
        };
        (seen == fullscreen).then_some(WindowStateOutcome {
            window,
            status: status(unchanged),
        })
    })
}

/// Hides or restores the border of `window`. A hide the peer could not reach is the client's
/// own title bar, reported as that refusal; a restore it could not reach is asked again.
pub fn submit_decoration<C: BridgeMutationTransport>(
    client: &mut C,
    epoch: u64,
    op: OperationId,
    window: WindowId,
    decorations: Decorations,
) -> Result<OperationResult<DecorationOutcome>, C::Error> {
    let command = BridgeCommand::SetDecorations {
        window,
        decorations,
    };
    let mut border_kept = false;
    let result = submit_state(client, epoch, op, command, |observed, unchanged| {
        let Observation::Decoration { hidden, ours } = *observed else {
            return None;
        };
        border_kept = decorations == Decorations::Hidden && !hidden;
        DecorationOutcome::confirm(window, decorations, hidden, ours, unchanged)
    })?;
    Ok(DecorationOutcome::settled(result, border_kept))
}
