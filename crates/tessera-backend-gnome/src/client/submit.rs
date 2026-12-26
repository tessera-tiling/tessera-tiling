// SPDX-License-Identifier: GPL-3.0-or-later
//! Operation submission: the extension command of a bridge command, its exchange, and the signals
//! the Shell reports while the bridge settles it.

use tessera_backend::Unanswered;
use tessera_backend_bridge::{BridgeCommand, BridgeSignal};

use super::*;

impl GnomeIpcClient {
    /// Checks the session, sends `command` and returns the extension's reply to it; `Err` inside
    /// says why the peer did not answer: not attempted, refused, or an unknown outcome.
    pub(super) fn send_command(
        &mut self,
        epoch: u64,
        operation_id: OperationId,
        command: BridgeCommand,
    ) -> Result<Result<OperationReply, Unanswered>, GnomeIpcError> {
        if epoch != self.epoch {
            return Err(GnomeIpcError::Fault(IpcFault::StaleEpoch {
                command_epoch: epoch,
                active_epoch: self.epoch,
            }));
        }
        let Some((cmd, needs)) = gnome_command(epoch, operation_id.0, command) else {
            return Ok(Err(Unanswered::Unavailable));
        };
        // The peer never announced it, or is gone: not attempted.
        let announced = self.announced_operations();
        if !self.is_connected() || !needs.iter().all(|op| announced.contains(*op)) {
            return Ok(Err(Unanswered::Unavailable));
        }
        if self.gate.resnapshot_required() {
            return Err(GnomeIpcError::Fault(IpcFault::ResnapshotRequired));
        }

        let resp = match self.exchange(&cmd, "OperationOutcome", &|r| {
            matches!(r, GnomeResponse::OperationOutcome(o) if o.operation_id() == operation_id.0)
        }) {
            Ok(resp) => resp,
            // The peer may still apply the change after we stop waiting, so the outcome is unknown.
            Err(err) if is_unanswered(&err) => return Ok(Err(Unanswered::TimedOut)),
            Err(err) => return Err(err),
        };
        match resp {
            GnomeResponse::OperationOutcome(outcome) => {
                if let (
                    BridgeCommand::SetGeometry { window, .. },
                    OperationReply::Applied {
                        observed_frame: Some(frame),
                        ..
                    },
                ) = (command, &outcome)
                    && let Some(frame) = frame.to_rect()
                {
                    self.gate.accept_frame_reply(window.raw(), frame);
                }
                Ok(Ok(outcome))
            }
            GnomeResponse::Refused { reason, .. } => {
                Ok(Err(Unanswered::Refused(denial_code(&reason))))
            }
            other => Err(GnomeIpcError::Fault(IpcFault::Serialization(format!(
                "unexpected operation response: {other:?}"
            )))),
        }
    }

    /// The next state the Shell reports before `until`, if any. Every event read on the
    /// way is ingested for the session driver.
    pub(super) fn next_bridge_signal(&mut self, until: Instant) -> Option<BridgeSignal> {
        self.next_signal(until, |event| match event {
            #[cfg(feature = "test-doubles")]
            GnomeEvent::WindowFrameChanged {
                window_id, frame, ..
            } => frame.to_rect().map(|frame| BridgeSignal::Frame {
                window: WindowId::new(*window_id),
                frame,
            }),
            GnomeEvent::ActiveWindowChanged { window_id, .. } => {
                Some(BridgeSignal::State(Observation::Focus {
                    window_id: *window_id,
                }))
            }
            GnomeEvent::WorkspaceChanged { workspace_id, .. } => {
                Some(BridgeSignal::State(Observation::Workspace {
                    workspace_id: *workspace_id,
                }))
            }
            _ => None,
        })
    }
}

/// The extension command for `command` and the operations it needs announced; `None` for a
/// command the extension has no counterpart for.
fn gnome_command(
    epoch: u64,
    operation_id: u64,
    command: BridgeCommand,
) -> Option<(GnomeCommand, &'static [BackendOperation])> {
    let state = |window: WindowId, action| GnomeCommand::SetWindowState {
        epoch,
        operation_id,
        window_id: window.raw(),
        action,
    };
    Some(match command {
        BridgeCommand::SetGeometry { window, target } => (
            GnomeCommand::MoveResizeWindow {
                epoch,
                operation_id,
                window_id: window.raw(),
                frame: WireRect::from_rect(target),
            },
            &[BackendOperation::WindowMove, BackendOperation::WindowResize],
        ),
        BridgeCommand::Focus { window } => (
            GnomeCommand::FocusWindow {
                epoch,
                operation_id,
                window_id: window.raw(),
            },
            &[BackendOperation::WindowFocusRequest],
        ),
        BridgeCommand::ActivateWorkspace { workspace } => (
            GnomeCommand::ActivateWorkspace {
                epoch,
                operation_id,
                workspace_id: workspace.raw(),
            },
            &[BackendOperation::WorkspaceActivate],
        ),
        BridgeCommand::MoveToWorkspace { window, workspace } => (
            GnomeCommand::MoveWindowToWorkspace {
                epoch,
                operation_id,
                window_id: window.raw(),
                workspace_id: workspace.raw(),
            },
            &[BackendOperation::WindowWorkspaceMove],
        ),
        BridgeCommand::SetSticky { window, sticky } => (
            state(
                window,
                if sticky {
                    WindowStateAction::PinSticky
                } else {
                    WindowStateAction::UnpinSticky
                },
            ),
            &[BackendOperation::WindowSticky],
        ),
        BridgeCommand::SetMaximized {
            window,
            maximized: true,
        } => (
            state(window, WindowStateAction::Maximize),
            &[BackendOperation::WindowMaximize],
        ),
        BridgeCommand::SetMaximized {
            window,
            maximized: false,
        } => (
            state(window, WindowStateAction::Unmaximize),
            &[BackendOperation::WindowUnmaximize],
        ),
        BridgeCommand::Minimize { window } => (
            state(window, WindowStateAction::Minimize),
            &[BackendOperation::WindowMinimize],
        ),
        BridgeCommand::SetFullscreen { window, fullscreen } => (
            state(
                window,
                if fullscreen {
                    WindowStateAction::EnterFullscreen
                } else {
                    WindowStateAction::ExitFullscreen
                },
            ),
            &[BackendOperation::WindowFullscreen],
        ),
        BridgeCommand::SetDecorations { .. } => return None,
    })
}
