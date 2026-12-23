// SPDX-License-Identifier: Elastic-2.0
use std::time::Duration;

use serde_json::Value;
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::request::{Frame, JsWindow, LayoutOperation, LayoutRequest};

/// Contract tests are not timing tests: a tight deadline flakes under CPU load.
/// Short deadlines belong only to the tests whose subject is the timeout.
pub const DEADLINE: Duration = Duration::from_secs(10);

/// An `Evaluate` request with every optional field empty.
pub fn make_eval_request(
    source: &str,
    windows: Vec<JsWindow>,
    screen_frame: Frame,
    state: Option<Value>,
    timeout_ms: u64,
) -> LayoutRequest {
    LayoutRequest {
        protocol_version: PROTOCOL_VERSION,
        operation: LayoutOperation::Evaluate,
        source: source.to_owned(),
        windows,
        screen_frame,
        state,
        extended_frames: None,
        timeout_ms,
    }
}

/// An `Evaluate` request using the shared [`DEADLINE`].
pub fn request(
    source: &str,
    windows: Vec<JsWindow>,
    screen_frame: Frame,
    state: Option<Value>,
) -> LayoutRequest {
    make_eval_request(
        source,
        windows,
        screen_frame,
        state,
        DEADLINE.as_millis() as u64,
    )
}
