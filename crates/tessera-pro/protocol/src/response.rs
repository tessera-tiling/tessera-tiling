// SPDX-License-Identifier: Elastic-2.0
//! Responses returned by the layout worker.
//!
//! Workers always answer with the protocol version they implement and an
//! explicit `error` slot. Invalid geometry is reported as an error code rather
//! than as a partially valid assignment map.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::request::UnconstrainedDimension;

/// A frame assigned by the custom layout script.
///
/// Unknown extra members are ignored, but the geometry
/// fields themselves are required.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JsFrame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Defaults to `true` when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_main: Option<bool>,
    /// Defaults to horizontal when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unconstrained_dimension: Option<UnconstrainedDimension>,
}

/// Typed failure codes shared with the application.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutErrorCode {
    /// The request violates a required-field or value constraint.
    InvalidRequest,
    /// The worker and the caller disagree on `PROTOCOL_VERSION`.
    ProtocolVersion,
    /// The layout script threw or could not be loaded.
    JsException,
    /// The layout returned a frame that is not finite, positive, or in scope.
    InvalidGeometry,
    /// The script exceeded its wall-clock budget.
    DeadlineExceeded,
    /// The requested operation is not supported by this contract version.
    UnsupportedOperation,
    /// The worker failed before producing a layout result.
    Internal,
    /// The worker process could not establish its mandatory OS sandbox
    /// (Landlock / seccomp-BPF) and refuses to evaluate untrusted scripts.
    SandboxUnavailable,
}

/// A serialized error with a stable machine-readable code.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutProblem {
    pub code: LayoutErrorCode,
    pub message: String,
}

impl LayoutProblem {
    #[must_use]
    pub fn new(code: LayoutErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// A complete layout evaluation response.
///
/// Every nullable field except `extends` is required on the wire: `null` is
/// the only spelling of "absent".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutResponse {
    pub protocol_version: u16,
    /// Assignment map keyed by the opaque window id; `null` when the script
    /// does not implement `getFrameAssignments`.
    #[serde(deserialize_with = "Option::deserialize")]
    pub assignments: Option<BTreeMap<String, JsFrame>>,
    /// Layout state after the operation; `null` means JavaScript `undefined`.
    #[serde(deserialize_with = "Option::deserialize")]
    pub state: Option<Value>,
    /// Command names exposed by the layout object.
    pub commands: Vec<String>,
    /// Built-in key declared by the script. Hosts must resolve it before
    /// evaluating geometry. Omitted when the script declares no extension.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub error: Option<LayoutProblem>,
}

impl LayoutResponse {
    /// Builds an empty response carrying a typed error.
    #[must_use]
    pub fn failure(
        protocol_version: u16,
        code: LayoutErrorCode,
        message: impl Into<String>,
    ) -> Self {
        Self {
            protocol_version,
            assignments: None,
            state: None,
            commands: Vec::new(),
            extends: None,
            error: Some(LayoutProblem::new(code, message)),
        }
    }

    /// Returns the error code, when this response is a failure.
    #[must_use]
    pub fn error_code(&self) -> Option<LayoutErrorCode> {
        self.error.as_ref().map(|problem| problem.code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn response_json() -> Value {
        json!({
            "protocol_version": crate::PROTOCOL_VERSION,
            "assignments": {},
            "state": null,
            "commands": [],
            "error": null
        })
    }

    #[test]
    fn accepts_a_complete_response() {
        let response: LayoutResponse =
            serde_json::from_value(response_json()).expect("valid response");
        assert_eq!(response.protocol_version, crate::PROTOCOL_VERSION);
        assert!(response.error.is_none());
        assert_eq!(response.extends, None);
        assert_eq!(
            serde_json::to_value(response).expect("legacy serialization"),
            response_json()
        );
    }

    #[test]
    fn extension_metadata_is_optional_and_round_trips() {
        let mut value = response_json();
        value["extends"] = json!("tall");
        let response: LayoutResponse = serde_json::from_value(value.clone()).expect("metadata");
        assert_eq!(response.extends.as_deref(), Some("tall"));
        assert_eq!(serde_json::to_value(response).expect("serializes"), value);
    }

    #[test]
    fn failure_helper_sets_the_stable_code() {
        let response = LayoutResponse::failure(
            crate::PROTOCOL_VERSION,
            LayoutErrorCode::InvalidGeometry,
            "bad",
        );
        assert_eq!(
            response.error_code(),
            Some(LayoutErrorCode::InvalidGeometry)
        );
        assert!(response.assignments.is_none());
    }
}
