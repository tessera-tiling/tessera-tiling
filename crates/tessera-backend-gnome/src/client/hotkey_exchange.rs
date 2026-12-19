// SPDX-License-Identifier: GPL-3.0-or-later
//! The hotkey commands of [`GnomeIpcClient`]: register and release the accelerators the Shell
//! grabs for this connection. A child of `client`, so it shares the connection's private state
//! (epoch, link, announced operations) without widening it.

use tessera_backend::capabilities::BackendOperation;
use tessera_backend::operation::{DiagnosticCode, OperationId};
use tessera_backend_bridge::IpcFault;

use super::{GnomeIpcClient, denial_code, is_unanswered};
use crate::error::GnomeIpcError;
use crate::hotkeys::{GnomeHotkeyDto, GnomeHotkeysRegistered, GnomeHotkeysReleased};
use crate::protocol::{GnomeCommand, GnomeResponse};

/// What the extension answered to a hotkey command, or why none was asked.
#[derive(Debug, Eq, PartialEq)]
pub enum HotkeyReply<T> {
    /// The extension's answer to this very command.
    Done(T),
    /// Not attempted: the extension never announced the operation, or is gone.
    Unsupported,
    /// The extension refused the command (a stale epoch, say), with its typed reason.
    Denied(DiagnosticCode),
    /// No answer before the deadline: the Shell may have grabbed the accelerators all the same.
    TimedOut,
}

impl GnomeIpcClient {
    /// Replaces the accelerators the extension has grabbed for this connection.
    pub fn submit_register_hotkeys(
        &mut self,
        epoch: u64,
        operation_id: OperationId,
        hotkeys: Vec<GnomeHotkeyDto>,
    ) -> Result<HotkeyReply<GnomeHotkeysRegistered>, GnomeIpcError> {
        let command = GnomeCommand::RegisterHotkeys {
            epoch,
            operation_id: operation_id.0,
            hotkeys,
        };
        self.hotkey_exchange(
            epoch,
            BackendOperation::GlobalHotkeyRegister,
            &command,
            &|response| {
                matches!(response, GnomeResponse::HotkeysRegistered(a) if a.operation_id == operation_id.0)
            },
            |response| match response {
                GnomeResponse::HotkeysRegistered(answer) => Some(answer),
                _ => None,
            },
        )
    }

    /// Lets go of every accelerator the extension has grabbed for this connection.
    pub fn submit_unregister_hotkeys(
        &mut self,
        epoch: u64,
        operation_id: OperationId,
    ) -> Result<HotkeyReply<GnomeHotkeysReleased>, GnomeIpcError> {
        let command = GnomeCommand::UnregisterHotkeys {
            epoch,
            operation_id: operation_id.0,
        };
        self.hotkey_exchange(
            epoch,
            BackendOperation::GlobalHotkeyUnregister,
            &command,
            &|response| {
                matches!(response, GnomeResponse::HotkeysReleased(a) if a.operation_id == operation_id.0)
            },
            |response| match response {
                GnomeResponse::HotkeysReleased(answer) => Some(answer),
                _ => None,
            },
        )
    }

    fn hotkey_exchange<T>(
        &mut self,
        epoch: u64,
        needs: BackendOperation,
        command: &GnomeCommand,
        matches: super::Matcher<'_>,
        answer: impl FnOnce(GnomeResponse) -> Option<T>,
    ) -> Result<HotkeyReply<T>, GnomeIpcError> {
        if epoch != self.epoch {
            return Err(GnomeIpcError::Fault(IpcFault::StaleEpoch {
                command_epoch: epoch,
                active_epoch: self.epoch,
            }));
        }
        if !self.is_connected() || !self.announced_operations().contains(needs) {
            return Ok(HotkeyReply::Unsupported);
        }
        let response = match self.exchange(command, "hotkey answer", matches) {
            Ok(response) => response,
            Err(error) if is_unanswered(&error) => {
                return Ok(HotkeyReply::TimedOut);
            }
            Err(error) => return Err(error),
        };
        match response {
            GnomeResponse::Refused { reason, .. } => Ok(HotkeyReply::Denied(denial_code(&reason))),
            other => answer(other).map(HotkeyReply::Done).ok_or_else(|| {
                GnomeIpcError::Fault(IpcFault::Serialization(
                    "unexpected hotkey response".to_owned(),
                ))
            }),
        }
    }
}
