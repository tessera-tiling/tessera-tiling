// SPDX-License-Identifier: Elastic-2.0
//! One request/response round trip with a live worker.

use std::sync::mpsc;
use std::time::Duration;

use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::frame::write_sidecar_frame;
use tessera_protocol::response::{LayoutErrorCode, LayoutResponse};

use super::Worker;
use crate::CustomLayoutError;

/// One request/response round trip with a live worker. It never discards the
/// worker: the caller does so on `Err`. A script's own error stays in `Ok`.
pub(super) fn exchange(
    worker: &mut Worker,
    payload: &[u8],
    deadline: Duration,
) -> Result<LayoutResponse, CustomLayoutError> {
    write_sidecar_frame(&mut worker.stdin, payload).map_err(|error| {
        CustomLayoutError::Transport(format!("could not send request: {error}"))
    })?;
    let read_result = worker
        .responses
        .recv_timeout(deadline)
        .map_err(|error| match error {
            mpsc::RecvTimeoutError::Timeout => CustomLayoutError::DeadlineExceeded { deadline },
            mpsc::RecvTimeoutError::Disconnected => {
                CustomLayoutError::WorkerFailed("worker exited without a response".to_owned())
            }
        })?;
    let bytes = match read_result {
        Ok(Some(bytes)) => bytes,
        Ok(None) => {
            return Err(CustomLayoutError::WorkerFailed(
                "worker closed the response stream".to_owned(),
            ));
        }
        Err(error) => {
            return Err(CustomLayoutError::Transport(format!(
                "could not read response: {error}"
            )));
        }
    };
    let response: LayoutResponse = serde_json::from_slice(&bytes).map_err(|error| {
        CustomLayoutError::WorkerFailed(format!("worker sent malformed JSON: {error}"))
    })?;
    if response.protocol_version != PROTOCOL_VERSION {
        return Err(CustomLayoutError::ProtocolVersion {
            expected: PROTOCOL_VERSION,
            actual: response.protocol_version,
        });
    }
    if response
        .error
        .as_ref()
        .is_some_and(|problem| problem.code == LayoutErrorCode::DeadlineExceeded)
    {
        return Err(CustomLayoutError::DeadlineExceeded { deadline });
    }
    Ok(response)
}
