// SPDX-License-Identifier: GPL-3.0-or-later
//! The mutation transport a bridge client implements, and the judging every bridge shares.
//!
//! A client only carries a [`BridgeCommand`] to its peer and hands back what the peer answered
//! and signalled. Confirmation is decided here, once for both bridges: a geometry reply with no
//! frame is pending, a frame the peer read right after the write is provisional, and a state
//! reply that does not show the requested state is settled against the peer's signals.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_backend::confirm::{FirstRead, settle_signalled, settle_signalled_frame};
use tessera_backend::facets::{
    DecorationOutcome, Decorations, FocusOutcome, GeometryOutcome, RequestStatus,
    WindowStateOutcome, WindowStickyOutcome, WindowWorkspaceMoveOutcome,
    WorkspaceActivationOutcome,
};
use tessera_backend::operation::{Clock, DiagnosticCode};
use tessera_backend::timing::BackendTimings;
use tessera_backend::{OperationId, OperationResult, WindowId};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_core::window::decoration_restore_needed;

use crate::IpcFault;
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

/// Why a command got no reply from the peer's script.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unanswered {
    /// No peer is connected, or it did not announce the command.
    Unavailable,
    /// The transport refused the command before the script answered.
    Refused(DiagnosticCode),
    /// No reply arrived within the command budget.
    TimedOut,
}

impl Unanswered {
    /// The result a command without a reply reports.
    #[must_use]
    pub const fn into_result<T>(self) -> OperationResult<T> {
        match self {
            Self::Unavailable => OperationResult::Unsupported {
                reason: DiagnosticCode::CapabilityUnavailable,
            },
            Self::Refused(reason) => OperationResult::Denied { reason },
            Self::TimedOut => OperationResult::timed_out(),
        }
    }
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

    /// How long a geometry request the peer has not shown yet stays pending.
    fn confirmation_timeout(&self) -> Duration {
        tessera_backend::timing::DEFAULT_CONFIRMATION_TIMEOUT
    }

    /// The last frame the peer reported for `window`.
    fn previous_frame(&self, window: WindowId) -> Option<Rect>;

    /// Records the frame the peer reported for `window`.
    fn record_frame(&mut self, window: WindowId, frame: Rect);
}

fn not_applied<C: BridgeMutationTransport, T>(
    client: &C,
    reply: OperationReply,
) -> Result<OperationResult<T>, IpcFault> {
    match reply {
        // An observation of another kind than the operation's confirms nothing.
        OperationReply::Applied { .. } | OperationReply::AppliedState { .. } => {
            Ok(OperationResult::unconfirmed())
        }
        OperationReply::Denied { reason, .. } => Ok(OperationResult::Denied {
            reason: client.denial_code(&reason),
        }),
        OperationReply::Unsupported { .. } => Ok(OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable,
        }),
        OperationReply::Error { message, .. } => Err(IpcFault::Serialization(message)),
    }
}

/// Moves and resizes `window` to `target` and judges the frame the peer shows.
pub fn submit_geometry<C: BridgeMutationTransport>(
    client: &mut C,
    epoch: u64,
    operation_id: OperationId,
    window: WindowId,
    target: Rect,
) -> Result<OperationResult<GeometryOutcome>, C::Error> {
    let previous = client.previous_frame(window);
    let reply = client.send_command(
        epoch,
        operation_id,
        BridgeCommand::SetGeometry { window, target },
    );
    let result = match reply {
        Err(error) => Err(error),
        Ok(Err(unanswered)) => Ok(unanswered.into_result()),
        Ok(Ok(OperationReply::Applied { observed_frame, .. })) => {
            let clock = client.clock();
            match observed_frame.and_then(|frame| frame.to_rect()) {
                // The peer answered before it read the window back: the frame is still to come.
                None => Ok(OperationResult::PendingConfirmation {
                    operation_id,
                    deadline: clock.now() + client.confirmation_timeout(),
                }),
                Some(first) => {
                    let timings = client.timings();
                    // The signal is dated on receipt, so it reads as earlier than the re-read.
                    let mut signalled_at = None;
                    let settled = settle_signalled_frame(
                        &*clock,
                        &timings,
                        target,
                        previous,
                        first,
                        FirstRead::Provisional,
                        |until| loop {
                            if let BridgeSignal::Frame {
                                window: changed,
                                frame,
                            } = client.next_signal(until)?
                                && changed == window
                            {
                                signalled_at = Some(clock.trace_now());
                                return Some(frame);
                            }
                        },
                    );
                    client.record_frame(window, settled.frame);
                    let read = clock.trace_now();
                    Ok(GeometryOutcome::confirm_with(
                        &*clock,
                        GeometryOutcome::classify(window, target, settled.frame, previous)
                            .with_times(signalled_at, Some(read)),
                    ))
                }
            }
        }
        Ok(Ok(other)) => not_applied(client, other).map_err(C::Error::from),
    };
    client.end_watch();
    result
}

/// Sends a state command and settles it: the reply confirms it, or a later signal does.
fn submit_state<C: BridgeMutationTransport, T>(
    client: &mut C,
    epoch: u64,
    operation_id: OperationId,
    command: BridgeCommand,
    mut confirm: impl FnMut(&Observation, bool) -> Option<T>,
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
            let first = confirm(&observed, unchanged);
            let settled = settle_signalled(
                &*clock,
                budget,
                first,
                |until| loop {
                    if let BridgeSignal::State(observation) = client.next_signal(until)? {
                        return Some(observation);
                    }
                },
                // A state the peer signalled changed after the request.
                |observation| confirm(&observation, false),
            );
            Ok(
                settled.map_or_else(OperationResult::unconfirmed, |outcome| {
                    OperationResult::applied(outcome, &*clock)
                }),
            )
        }
        Ok(Ok(other)) => not_applied(client, other).map_err(C::Error::from),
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
    let hide = decorations == Decorations::Hidden;
    let command = BridgeCommand::SetDecorations {
        window,
        decorations,
    };
    let mut border_kept = false;
    let result = submit_state(client, epoch, op, command, |observed, unchanged| {
        let Observation::Decoration { hidden, ours } = *observed else {
            return None;
        };
        let reached = if hide {
            hidden
        } else {
            !decoration_restore_needed(hidden, ours)
        };
        border_kept = hide && !reached;
        reached.then_some(if unchanged {
            DecorationOutcome::NoOp {
                window,
                decorations,
            }
        } else {
            DecorationOutcome::Executed {
                window,
                decorations,
            }
        })
    })?;
    Ok(match result {
        OperationResult::Partial { observed: None, .. } if border_kept => OperationResult::Denied {
            reason: DiagnosticCode::ClientSideDecoratedRefused,
        },
        other => other,
    })
}
