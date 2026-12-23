// SPDX-License-Identifier: Elastic-2.0
//! Checks on what crosses the trust boundary: the request before it reaches
//! JavaScript, and what the script returns before it reaches the host.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use tessera_core::geometry::Rect;
use tessera_protocol::request::{LayoutOperation, LayoutRequest};
use tessera_protocol::response::{JsFrame, LayoutErrorCode};

use super::Failure;
use crate::MAX_SOURCE_BYTES;
use crate::geometry::assignment_rect;
use tessera_protocol::request::MAX_WIRE_ENTRIES;

pub(super) fn validate_request(request: &LayoutRequest) -> Result<(), Failure> {
    validate_scalars(request)?;
    let ids = validate_windows(request)?;
    validate_extended_frames(request, &ids)?;
    validate_operation(&request.operation)
}

fn invalid(message: impl Into<String>) -> Failure {
    Failure::new(LayoutErrorCode::InvalidRequest, message)
}

fn validate_scalars(request: &LayoutRequest) -> Result<(), Failure> {
    if request.protocol_version != tessera_protocol::PROTOCOL_VERSION {
        return Err(Failure::new(
            LayoutErrorCode::ProtocolVersion,
            format!(
                "worker protocol version is {}, request uses {}",
                tessera_protocol::PROTOCOL_VERSION,
                request.protocol_version
            ),
        ));
    }
    if request.timeout_ms == 0 {
        return Err(invalid("timeout_ms must be greater than zero"));
    }
    if request.source.is_empty() || request.source.len() > MAX_SOURCE_BYTES {
        return Err(invalid(format!(
            "source must be 1..={MAX_SOURCE_BYTES} bytes"
        )));
    }
    if !request.screen_frame.is_finite_and_positive() {
        return Err(invalid(
            "screen frame must be finite with positive width and height",
        ));
    }
    Ok(())
}

/// Checks window count, frames and id uniqueness; returns the known ids.
fn validate_windows(request: &LayoutRequest) -> Result<BTreeSet<&str>, Failure> {
    if request.windows.len() > MAX_WIRE_ENTRIES {
        return Err(invalid(format!(
            "at most {MAX_WIRE_ENTRIES} windows are supported"
        )));
    }
    for window in &request.windows {
        if window.id.is_empty() {
            return Err(invalid("window id must not be empty"));
        }
        if !window.frame.is_finite() {
            return Err(invalid(format!(
                "window `{}` has a non-finite frame",
                window.id
            )));
        }
    }
    let mut seen = BTreeSet::new();
    for window in &request.windows {
        if !seen.insert(window.id.as_str()) {
            return Err(invalid(format!(
                "window id `{}` appears more than once",
                window.id
            )));
        }
    }
    Ok(seen)
}

fn validate_extended_frames(request: &LayoutRequest, ids: &BTreeSet<&str>) -> Result<(), Failure> {
    let Some(frames) = &request.extended_frames else {
        return Ok(());
    };
    if frames.len() > MAX_WIRE_ENTRIES {
        return Err(invalid("too many extended frames"));
    }
    let mut extended_ids = BTreeSet::new();
    for window in frames {
        if !ids.contains(window.id.as_str())
            || !extended_ids.insert(window.id.as_str())
            || !window.frame.is_finite_and_positive()
        {
            return Err(invalid(
                "extended frames must have unique known window ids and finite positive geometry",
            ));
        }
    }
    Ok(())
}

fn validate_operation(operation: &LayoutOperation) -> Result<(), Failure> {
    match operation {
        LayoutOperation::Command { command, .. } if command.is_empty() => {
            Err(invalid("command name must not be empty"))
        }
        LayoutOperation::Describe
        | LayoutOperation::Evaluate
        | LayoutOperation::Change { .. }
        | LayoutOperation::Command { .. } => Ok(()),
    }
}

pub(super) fn parse_assignments(
    raw: &str,
    request: &LayoutRequest,
    screen: Rect,
) -> Result<Option<BTreeMap<String, JsFrame>>, Failure> {
    let value: Value = serde_json::from_str(raw).map_err(|error| {
        Failure::new(
            LayoutErrorCode::InvalidGeometry,
            format!("getFrameAssignments did not produce JSON: {error}"),
        )
    })?;
    if value.is_null() {
        return Ok(None);
    }
    let object = value.as_object().ok_or_else(|| {
        Failure::new(
            LayoutErrorCode::InvalidGeometry,
            "getFrameAssignments must return an object or null",
        )
    })?;
    if object.len() > MAX_WIRE_ENTRIES {
        return Err(Failure::new(
            LayoutErrorCode::InvalidGeometry,
            format!("assignment map exceeds {MAX_WIRE_ENTRIES} entries"),
        ));
    }

    let mut assignments = BTreeMap::new();
    for (id, raw_frame) in object {
        assignments.insert(
            id.clone(),
            parse_assignment(id, raw_frame, request, screen)?,
        );
    }
    Ok(Some(assignments))
}

fn parse_assignment(
    id: &str,
    raw_frame: &Value,
    request: &LayoutRequest,
    screen: Rect,
) -> Result<JsFrame, Failure> {
    let mut frame: JsFrame = serde_json::from_value(raw_frame.clone()).map_err(|error| {
        Failure::new(
            LayoutErrorCode::InvalidGeometry,
            format!("assignment for `{id}` is malformed: {error}"),
        )
    })?;
    let rect = assignment_rect(request, id, &frame, screen)
        .map_err(|detail| Failure::new(LayoutErrorCode::InvalidGeometry, detail))?;
    frame.x = f64::from(rect.x());
    frame.y = f64::from(rect.y());
    frame.width = f64::from(rect.width());
    frame.height = f64::from(rect.height());
    Ok(frame)
}

/// Deepest state nesting accepted from the script, kept below the host
/// JSON parser's own recursion limit.
const MAX_STATE_DEPTH: usize = 126;

pub(super) fn parse_updated_state(raw: &str) -> Result<Option<Value>, Failure> {
    let value: Value = serde_json::from_str(raw).map_err(|error| {
        Failure::new(
            LayoutErrorCode::JsException,
            format!("layout returned a non-JSON state: {error}"),
        )
    })?;
    if value.is_null() {
        return Ok(None);
    }
    if json_depth(&value) > MAX_STATE_DEPTH {
        return Err(Failure::new(
            LayoutErrorCode::JsException,
            "layout returned a state that exceeds the maximum nesting depth",
        ));
    }
    Ok(Some(value))
}

fn json_depth(value: &Value) -> usize {
    let mut max_depth = 0;
    let mut stack = vec![(value, 0)];
    while let Some((val, depth)) = stack.pop() {
        max_depth = max_depth.max(depth);
        match val {
            Value::Array(arr) => {
                for item in arr {
                    stack.push((item, depth + 1));
                }
            }
            Value::Object(obj) => {
                for item in obj.values() {
                    stack.push((item, depth + 1));
                }
            }
            _ => {}
        }
    }
    max_depth
}
