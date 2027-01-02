// SPDX-License-Identifier: Elastic-2.0
//! `Frame` and the `LayoutRequest` envelope.

use serde_json::{Value, json};
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::request::{Frame, JsWindow, LayoutOperation, LayoutRequest};

use super::{assert_roundtrip, rejection};

fn request_json() -> Value {
    json!({
        "protocol_version": PROTOCOL_VERSION,
        "operation": { "kind": "evaluate" },
        "source": "function layout() {}",
        "windows": [{
            "id": "win-1",
            "frame": { "x": 0.0, "y": 0.0, "width": 100.0, "height": 100.0 },
            "isFocused": true
        }],
        "screen_frame": { "x": 0.0, "y": 0.0, "width": 1920.0, "height": 1080.0 },
        "state": null,
        "extended_frames": null,
        "timeout_ms": 250
    })
}

#[test]
fn frame_finite_and_positive_vectors() {
    // (name, frame, is_finite, is_finite_and_positive)
    let vectors = [
        (
            "standard positive dimensions",
            Frame::new(0.0, 0.0, 800.0, 600.0),
            true,
            true,
        ),
        (
            "negative origin with positive dimensions",
            Frame::new(-1920.0, -1080.0, 1920.0, 1080.0),
            true,
            true,
        ),
        (
            "fractional coordinates and dimensions",
            Frame::new(10.5, 20.25, 100.125, 200.875),
            true,
            true,
        ),
        ("zero width", Frame::new(0.0, 0.0, 0.0, 600.0), true, false),
        ("zero height", Frame::new(0.0, 0.0, 800.0, 0.0), true, false),
        (
            "negative width",
            Frame::new(0.0, 0.0, -800.0, 600.0),
            true,
            false,
        ),
        (
            "negative height",
            Frame::new(0.0, 0.0, 800.0, -600.0),
            true,
            false,
        ),
        (
            "infinite x coordinate",
            Frame::new(f64::INFINITY, 0.0, 800.0, 600.0),
            false,
            false,
        ),
        (
            "negative infinite height",
            Frame::new(0.0, 0.0, 800.0, f64::NEG_INFINITY),
            false,
            false,
        ),
        (
            "NaN width",
            Frame::new(0.0, 0.0, f64::NAN, 600.0),
            false,
            false,
        ),
    ];

    for (name, frame, finite, finite_and_positive) in vectors {
        assert_eq!(frame.is_finite(), finite, "is_finite for {name}");
        assert_eq!(
            frame.is_finite_and_positive(),
            finite_and_positive,
            "is_finite_and_positive for {name}"
        );
    }
}

#[test]
fn frame_wire_shape() {
    assert_roundtrip(
        &Frame::new(10.5, 20.5, 1280.0, 720.0),
        json!({ "x": 10.5, "y": 20.5, "width": 1280.0, "height": 720.0 }),
    );
}

#[test]
fn frame_rejects_unknown_fields() {
    let message = rejection::<Frame>(json!({
        "x": 0.0,
        "y": 0.0,
        "width": 100.0,
        "height": 100.0,
        "depth": 1.0
    }));
    assert!(message.contains("unknown field"), "{message}");
}

#[test]
fn layout_request_roundtrip_vectors() {
    let window = |id: &str, frame: Frame, is_focused: bool| JsWindow {
        id: id.to_owned(),
        application_identity: None,
        window_role: None,
        coordinate_space: None,
        frame,
        is_focused,
    };
    let screen = Frame::new(0.0, 0.0, 1920.0, 1080.0);
    let request =
        |operation, source: &str, windows, state, extended_frames, timeout_ms| LayoutRequest {
            protocol_version: PROTOCOL_VERSION,
            operation,
            source: source.to_owned(),
            windows,
            screen_frame: screen,
            state,
            extended_frames,
            timeout_ms,
        };

    assert_roundtrip(
        &request(
            LayoutOperation::Evaluate,
            "function layout() { return {}; }",
            vec![],
            None,
            None,
            100,
        ),
        json!({
            "protocol_version": PROTOCOL_VERSION,
            "operation": { "kind": "evaluate" },
            "source": "function layout() { return {}; }",
            "windows": [],
            "screen_frame": { "x": 0.0, "y": 0.0, "width": 1920.0, "height": 1080.0 },
            "state": null,
            "extended_frames": null,
            "timeout_ms": 100
        }),
    );

    assert_roundtrip(
        &request(
            LayoutOperation::Command {
                command: "cycle-layout".to_owned(),
                focused_window: Some("w-focused".to_owned()),
            },
            "class CustomLayout {}",
            vec![
                window("w-focused", Frame::new(10.0, 20.0, 800.0, 600.0), true),
                window("w-other", Frame::new(820.0, 20.0, 800.0, 600.0), false),
            ],
            Some(json!({ "mainCount": 1, "nested": { "ratio": 0.5 } })),
            Some(vec![window(
                "w-extended",
                Frame::new(0.0, 0.0, 960.0, 1080.0),
                false,
            )]),
            500,
        ),
        json!({
            "protocol_version": PROTOCOL_VERSION,
            "operation": {
                "kind": "command",
                "command": "cycle-layout",
                "focused_window": "w-focused"
            },
            "source": "class CustomLayout {}",
            "windows": [
                {
                    "id": "w-focused",
                    "frame": { "x": 10.0, "y": 20.0, "width": 800.0, "height": 600.0 },
                    "isFocused": true
                },
                {
                    "id": "w-other",
                    "frame": { "x": 820.0, "y": 20.0, "width": 800.0, "height": 600.0 },
                    "isFocused": false
                }
            ],
            "screen_frame": { "x": 0.0, "y": 0.0, "width": 1920.0, "height": 1080.0 },
            "state": { "mainCount": 1, "nested": { "ratio": 0.5 } },
            "extended_frames": [{
                "id": "w-extended",
                "frame": { "x": 0.0, "y": 0.0, "width": 960.0, "height": 1080.0 },
                "isFocused": false
            }],
            "timeout_ms": 500
        }),
    );
}

#[test]
fn layout_request_required_fields_and_nullable_rules() {
    let all = [
        "protocol_version",
        "operation",
        "source",
        "windows",
        "screen_frame",
        "state",
        "extended_frames",
        "timeout_ms",
    ];
    for field in all {
        let mut raw = request_json();
        raw.as_object_mut().unwrap().remove(field);
        rejection::<LayoutRequest>(raw);
    }

    let non_nullable = [
        "protocol_version",
        "operation",
        "source",
        "windows",
        "screen_frame",
        "timeout_ms",
    ];
    for field in non_nullable {
        let mut raw = request_json();
        raw[field] = Value::Null;
        rejection::<LayoutRequest>(raw);
    }

    let request: LayoutRequest = serde_json::from_value(request_json()).expect("null slots");
    assert_eq!(request.state, None);
    assert_eq!(request.extended_frames, None);
}

#[test]
fn layout_request_rejects_unknown_fields() {
    let camel_case_keys = [
        ("protocolVersion", json!(1)),
        (
            "screenFrame",
            json!({ "x": 0, "y": 0, "width": 10, "height": 10 }),
        ),
        ("extendedFrames", Value::Null),
        ("timeoutMs", json!(200)),
        ("extra_field", json!("unexpected")),
    ];
    for (key, value) in camel_case_keys {
        let mut raw = request_json();
        raw[key] = value;
        let message = rejection::<LayoutRequest>(raw);
        assert!(message.contains("unknown field"), "{key}: {message}");
    }
}

#[test]
fn layout_request_rejects_malformed_json() {
    serde_json::from_str::<LayoutRequest>("not json at all !!!").expect_err("not JSON");
}
