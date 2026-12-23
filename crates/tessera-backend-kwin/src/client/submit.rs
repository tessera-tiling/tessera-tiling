// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut commands: each queues one command through the round trip and answers what the
//! script grabbed or let go of. Window and workspace commands go through the bridge transport.

use tessera_backend::capabilities::BackendOperation;
use tessera_backend::operation::{DiagnosticCode, OperationId, OperationResult};
use tessera_backend_bridge::IpcFault;

use super::KWinIpcClient;
use crate::error::KWinIpcError;
use crate::protocol::{
    DENIED_CLIENT_SIDE, DENIED_FULLSCREEN, DENIED_UNKNOWN_WINDOW, DENIED_UNKNOWN_WORKSPACE,
    DENIED_WINDOW_FIXED, KWinCommand, KWinResponse, OperationReply, WireHotkey,
};

impl KWinIpcClient {
    /// Replaces the shortcuts the script grabs with `hotkeys`; answers the ids it grabbed.
    pub fn submit_register_hotkeys(
        &self,
        epoch: u64,
        operation_id: OperationId,
        hotkeys: Vec<WireHotkey>,
    ) -> Result<OperationResult<Vec<u32>>, KWinIpcError> {
        self.shared.state().woken.registered(&hotkeys);
        let command = KWinCommand::RegisterHotkeys {
            epoch,
            operation_id: operation_id.0,
            hotkeys,
        };
        self.submit_hotkeys(
            epoch,
            BackendOperation::GlobalHotkeyRegister,
            operation_id,
            command,
            |response| match response {
                KWinResponse::HotkeysRegistered {
                    operation_id: answered,
                    registered,
                } => Some((answered, registered)),
                _ => None,
            },
        )
    }

    /// Lets go of every shortcut the script grabbed; answers how many there were.
    pub fn submit_unregister_hotkeys(
        &self,
        epoch: u64,
        operation_id: OperationId,
    ) -> Result<OperationResult<u32>, KWinIpcError> {
        let command = KWinCommand::UnregisterHotkeys {
            epoch,
            operation_id: operation_id.0,
        };
        self.submit_hotkeys(
            epoch,
            BackendOperation::GlobalHotkeyUnregister,
            operation_id,
            command,
            |response| match response {
                KWinResponse::HotkeysReleased {
                    operation_id: answered,
                    released,
                } => Some((answered, released)),
                _ => None,
            },
        )
    }

    /// Sends a shortcut command; `answer` picks the operation id and payload out of the response
    /// the command is answered with, and any other response is read as an operation outcome.
    fn submit_hotkeys<T>(
        &self,
        epoch: u64,
        needs: BackendOperation,
        operation_id: OperationId,
        command: KWinCommand,
        answer: impl FnOnce(KWinResponse) -> Option<(u64, T)>,
    ) -> Result<OperationResult<T>, KWinIpcError> {
        let response = match self.dispatch_response(epoch, &[needs], command)? {
            Ok(response) => response,
            Err(unanswered) => return Ok(unanswered.into_result()),
        };
        if let KWinResponse::OperationOutcome(outcome) = response {
            return not_applied(outcome);
        }
        let Some((answered, payload)) = answer(response) else {
            return Err(KWinIpcError::Fault(IpcFault::Serialization(
                "unexpected shortcut response".to_owned(),
            )));
        };
        if answered != operation_id.0 {
            return Err(KWinIpcError::Fault(IpcFault::Serialization(format!(
                "outcome for operation {answered}, expected {}",
                operation_id.0
            ))));
        }
        Ok(OperationResult::applied(
            payload,
            self.shared.clock.as_ref(),
        ))
    }
}

/// The diagnostic a `Denied` reason of the script stands for.
pub(crate) fn denial_code(reason: &str) -> DiagnosticCode {
    match reason {
        DENIED_CLIENT_SIDE => DiagnosticCode::ClientSideDecoratedRefused,
        DENIED_FULLSCREEN => DiagnosticCode::WindowFullscreen,
        DENIED_UNKNOWN_WINDOW => DiagnosticCode::WindowNotFound,
        DENIED_WINDOW_FIXED => DiagnosticCode::WindowFixed,
        DENIED_UNKNOWN_WORKSPACE => DiagnosticCode::WorkspaceNotFound,
        _ => DiagnosticCode::RequestFailed,
    }
}

/// The result of a shortcut command the script answered with an operation outcome.
fn not_applied<T>(outcome: OperationReply) -> Result<OperationResult<T>, KWinIpcError> {
    match outcome {
        OperationReply::Applied { .. } | OperationReply::AppliedState { .. } => {
            Ok(OperationResult::unconfirmed())
        }
        OperationReply::Denied { reason, .. } => Ok(OperationResult::Denied {
            reason: denial_code(&reason),
        }),
        OperationReply::Unsupported { .. } => Ok(OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable,
        }),
        OperationReply::Error { message, .. } => {
            Err(KWinIpcError::Fault(IpcFault::Serialization(message)))
        }
    }
}
