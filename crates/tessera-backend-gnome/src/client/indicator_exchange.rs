// SPDX-License-Identifier: GPL-3.0-or-later
//! The indicator commands of [`GnomeIpcClient`]: draw, remove, and the sink the activations reach.
//! A child of `client`, so it shares the connection's private state without widening it.

use super::{GnomeIpcClient, is_unanswered};
use crate::indicator::{ActivationSink, INDICATOR_OPERATION, IndicatorChannelError};
use crate::protocol::{GnomeCommand, GnomeResponse};

impl GnomeIpcClient {
    /// Whether the connected extension announced that it draws the panel indicator.
    pub fn indicator_announced(&self) -> bool {
        self.is_connected()
            && self
                .supported_operations
                .iter()
                .any(|op| op == INDICATOR_OPERATION)
    }

    /// Whether an extension of this client ever announced the panel indicator, also after that
    /// connection is gone: its menu is what the person presses once the next one is up.
    pub fn indicator_was_announced(&self) -> bool {
        self.indicator_once
    }

    /// Where activations of indicator entries go; `None` drops them.
    pub fn set_indicator_sink(&mut self, sink: Option<ActivationSink>) {
        self.indicator_sink = sink;
    }

    pub(crate) fn indicator_sink(&self) -> Option<&ActivationSink> {
        self.indicator_sink.as_ref()
    }

    /// Draws the JSON `payload` and waits for the extension's confirmation.
    pub fn publish_indicator(&mut self, payload: &[u8]) -> Result<(), IndicatorChannelError> {
        let indicator: serde_json::Value =
            serde_json::from_slice(payload).map_err(|_| IndicatorChannelError::Malformed)?;
        let seq = indicator
            .get("seq")
            .and_then(serde_json::Value::as_u64)
            .ok_or(IndicatorChannelError::Malformed)?;
        let operation_id = self.next_indicator_operation();
        let command = GnomeCommand::PublishIndicator {
            epoch: self.epoch,
            operation_id,
            indicator,
        };
        match self.indicator_exchange(&command, operation_id)? {
            GnomeResponse::IndicatorPublished(answer) if answer.seq == seq => Ok(()),
            _ => Err(IndicatorChannelError::Unconfirmed),
        }
    }

    /// Takes the indicator away and waits for the extension's confirmation.
    pub fn remove_indicator(&mut self) -> Result<(), IndicatorChannelError> {
        let operation_id = self.next_indicator_operation();
        let command = GnomeCommand::RemoveIndicator {
            epoch: self.epoch,
            operation_id,
        };
        match self.indicator_exchange(&command, operation_id)? {
            GnomeResponse::IndicatorRemoved(_) => Ok(()),
            _ => Err(IndicatorChannelError::Unconfirmed),
        }
    }

    fn next_indicator_operation(&mut self) -> u64 {
        self.indicator_operation += 1;
        self.indicator_operation
    }

    fn indicator_exchange(
        &mut self,
        command: &GnomeCommand,
        operation_id: u64,
    ) -> Result<GnomeResponse, IndicatorChannelError> {
        if !self.indicator_announced() {
            return Err(IndicatorChannelError::Unsupported);
        }
        let answers = |response: &GnomeResponse| match response {
            GnomeResponse::IndicatorPublished(a) => a.operation_id == operation_id,
            GnomeResponse::IndicatorRemoved(a) => a.operation_id == operation_id,
            GnomeResponse::Refused { .. } => true,
            _ => false,
        };
        match self.exchange(command, "indicator answer", &answers) {
            Ok(GnomeResponse::Refused { reason, .. }) => {
                Err(IndicatorChannelError::Refused(reason))
            }
            Ok(response) => Ok(response),
            Err(error) if is_unanswered(&error) => Err(IndicatorChannelError::Unconfirmed),
            Err(error) => Err(error.into()),
        }
    }
}
