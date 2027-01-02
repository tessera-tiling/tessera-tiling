// SPDX-License-Identifier: Elastic-2.0
//! `LayoutResponse`, `LayoutProblem`, `LayoutErrorCode`, `JsFrame` and `UnconstrainedDimension`.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::request::UnconstrainedDimension;
use tessera_protocol::response::{JsFrame, LayoutErrorCode, LayoutProblem, LayoutResponse};

use super::{assert_roundtrip, rejection};

fn response_json() -> Value {
    json!({
        "protocol_version": PROTOCOL_VERSION,
        "assignments": {},
        "state": null,
        "commands": [],
        "error": null
    })
}

#[test]
fn unconstrained_dimension_wire_forms() {
    assert_roundtrip(&UnconstrainedDimension::Horizontal, json!("horizontal"));
    assert_roundtrip(&UnconstrainedDimension::Vertical, json!("vertical"));
    for invalid in ["Horizontal", "VERTICAL", "none", "both", "diagonal", ""] {
        rejection::<UnconstrainedDimension>(json!(invalid));
    }
}

#[test]
fn js_frame_roundtrip_vectors() {
    let frame = |x, y, width, height, is_main, unconstrained_dimension| JsFrame {
        x,
        y,
        width,
        height,
        is_main,
        unconstrained_dimension,
    };
    assert_roundtrip(
        &frame(0.0, 0.0, 640.0, 480.0, None, None),
        json!({ "x": 0.0, "y": 0.0, "width": 640.0, "height": 480.0 }),
    );
    assert_roundtrip(
        &frame(
            640.0,
            0.0,
            640.0,
            480.0,
            Some(true),
            Some(UnconstrainedDimension::Horizontal),
        ),
        json!({
            "x": 640.0,
            "y": 0.0,
            "width": 640.0,
            "height": 480.0,
            "isMain": true,
            "unconstrainedDimension": "horizontal"
        }),
    );
    assert_roundtrip(
        &frame(
            0.0,
            480.0,
            1280.0,
            480.0,
            Some(false),
            Some(UnconstrainedDimension::Vertical),
        ),
        json!({
            "x": 0.0,
            "y": 480.0,
            "width": 1280.0,
            "height": 480.0,
            "isMain": false,
            "unconstrainedDimension": "vertical"
        }),
    );
}

#[test]
fn js_frame_ignores_extra_members_from_scripts() {
    // Unlike `JsWindow`, a script may return members the protocol does not know.
    let frame: JsFrame = serde_json::from_value(json!({
        "x": 10.0,
        "y": 20.0,
        "width": 100.0,
        "height": 200.0,
        "isMain": true,
        "unconstrainedDimension": "horizontal",
        "customExtensionData": { "depth": 5 },
        "debugTag": "pane-left"
    }))
    .expect("JsFrame must tolerate unknown members");
    assert_eq!(frame.x, 10.0);
    assert_eq!(frame.is_main, Some(true));
    assert_eq!(
        frame.unconstrained_dimension,
        Some(UnconstrainedDimension::Horizontal)
    );

    // snake_case spellings are extra members too, so the optional fields stay empty.
    let frame: JsFrame = serde_json::from_value(json!({
        "x": 0.0,
        "y": 0.0,
        "width": 50.0,
        "height": 50.0,
        "is_main": true,
        "unconstrained_dimension": "vertical"
    }))
    .expect("snake_case members are ignored");
    assert_eq!(frame.is_main, None);
    assert_eq!(frame.unconstrained_dimension, None);
}

#[test]
fn layout_error_code_wire_forms() {
    let vectors = [
        (LayoutErrorCode::InvalidRequest, "invalid_request"),
        (LayoutErrorCode::ProtocolVersion, "protocol_version"),
        (LayoutErrorCode::JsException, "js_exception"),
        (LayoutErrorCode::InvalidGeometry, "invalid_geometry"),
        (LayoutErrorCode::DeadlineExceeded, "deadline_exceeded"),
        (
            LayoutErrorCode::UnsupportedOperation,
            "unsupported_operation",
        ),
        (LayoutErrorCode::Internal, "internal"),
        (LayoutErrorCode::SandboxUnavailable, "sandbox_unavailable"),
    ];
    for (code, wire) in vectors {
        assert_roundtrip(&code, json!(wire));
    }
    for invalid in [
        "invalidRequest",
        "InvalidRequest",
        "PROTOCOL_VERSION",
        "kernel_panic",
        "",
    ] {
        rejection::<LayoutErrorCode>(json!(invalid));
    }
}

#[test]
fn layout_problem_wire_shape() {
    assert_roundtrip(
        &LayoutProblem::new(LayoutErrorCode::InvalidGeometry, "non-finite width: NaN"),
        json!({ "code": "invalid_geometry", "message": "non-finite width: NaN" }),
    );
}

#[test]
fn layout_problem_rejects_unknown_fields() {
    let message = rejection::<LayoutProblem>(json!({
        "code": "invalid_geometry",
        "message": "bad frame",
        "stack_trace": "..."
    }));
    assert!(message.contains("unknown field"), "{message}");
}

#[test]
fn layout_response_roundtrip_vectors() {
    let frame = |x, is_main, unconstrained_dimension| JsFrame {
        x,
        y: 0.0,
        width: 960.0,
        height: 1080.0,
        is_main,
        unconstrained_dimension,
    };
    let response = |assignments, state, commands: &[&str]| LayoutResponse {
        protocol_version: PROTOCOL_VERSION,
        assignments,
        state,
        commands: commands
            .iter()
            .map(|command| (*command).to_owned())
            .collect(),
        extends: None,
        error: None,
    };

    assert_roundtrip(&response(Some(BTreeMap::new()), None, &[]), response_json());

    let assignments = BTreeMap::from([
        (
            "win-1".to_owned(),
            frame(0.0, Some(true), Some(UnconstrainedDimension::Horizontal)),
        ),
        ("win-2".to_owned(), frame(960.0, Some(false), None)),
    ]);
    assert_roundtrip(
        &response(
            Some(assignments),
            Some(json!({ "splitRatio": 0.5 })),
            &["toggle-direction", "expand"],
        ),
        json!({
            "protocol_version": PROTOCOL_VERSION,
            "assignments": {
                "win-1": {
                    "x": 0.0,
                    "y": 0.0,
                    "width": 960.0,
                    "height": 1080.0,
                    "isMain": true,
                    "unconstrainedDimension": "horizontal"
                },
                "win-2": {
                    "x": 960.0,
                    "y": 0.0,
                    "width": 960.0,
                    "height": 1080.0,
                    "isMain": false
                }
            },
            "state": { "splitRatio": 0.5 },
            "commands": ["toggle-direction", "expand"],
            "error": null
        }),
    );

    // The script omitted `getFrameAssignments`.
    assert_roundtrip(
        &response(None, None, &["cmd"]),
        json!({
            "protocol_version": PROTOCOL_VERSION,
            "assignments": null,
            "state": null,
            "commands": ["cmd"],
            "error": null
        }),
    );
}

#[test]
fn layout_response_failure_helper_vectors() {
    let failure_cases = [
        (
            LayoutErrorCode::InvalidRequest,
            "missing required property `source`",
        ),
        (
            LayoutErrorCode::ProtocolVersion,
            "expected protocol version 1, received 2",
        ),
        (
            LayoutErrorCode::JsException,
            "ReferenceError: undefinedVariable is not defined",
        ),
        (
            LayoutErrorCode::InvalidGeometry,
            "window frame contains NaN coordinate",
        ),
        (
            LayoutErrorCode::DeadlineExceeded,
            "execution timeout after 250ms",
        ),
        (
            LayoutErrorCode::UnsupportedOperation,
            "unsupported layout operation",
        ),
        (
            LayoutErrorCode::Internal,
            "quickjs runtime failed to allocate memory",
        ),
        (
            LayoutErrorCode::SandboxUnavailable,
            "sandbox unavailable on this host",
        ),
    ];

    for (code, message) in failure_cases {
        let response = LayoutResponse::failure(PROTOCOL_VERSION, code, message);
        assert_eq!(response.error_code(), Some(code));
        assert_roundtrip(
            &response,
            json!({
                "protocol_version": PROTOCOL_VERSION,
                "assignments": null,
                "state": null,
                "commands": [],
                "error": { "code": serde_json::to_value(code).unwrap(), "message": message }
            }),
        );
    }
}

#[test]
fn layout_response_required_fields_and_nullable_rules() {
    for field in [
        "protocol_version",
        "assignments",
        "state",
        "commands",
        "error",
    ] {
        let mut raw = response_json();
        raw.as_object_mut().unwrap().remove(field);
        rejection::<LayoutResponse>(raw);
    }

    for non_nullable in ["protocol_version", "commands"] {
        let mut raw = response_json();
        raw[non_nullable] = Value::Null;
        rejection::<LayoutResponse>(raw);
    }

    let mut raw = response_json();
    raw["assignments"] = Value::Null;
    let response: LayoutResponse = serde_json::from_value(raw).expect("nullable slots accept null");
    assert_eq!(response.assignments, None);
    assert_eq!(response.state, None);
    assert_eq!(response.error, None);
}

#[test]
fn layout_response_rejects_unknown_fields() {
    let keys = [
        ("protocolVersion", json!(1)),
        ("mainPaneRatio", Value::Null),
        ("worker_metrics", json!({ "cpu_time": 12 })),
        ("extra_response_slot", json!(true)),
    ];
    for (key, value) in keys {
        let mut raw = response_json();
        raw[key] = value;
        let message = rejection::<LayoutResponse>(raw);
        assert!(message.contains("unknown field"), "{key}: {message}");
    }
}
