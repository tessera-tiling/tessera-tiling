// SPDX-License-Identifier: Elastic-2.0
//! `ApplicationIdentity`, `WindowRole`, `Rotation`, `CoordinateSpace` and `JsWindow`.

use serde_json::{Value, json};
use tessera_protocol::request::{
    ApplicationIdentity, CoordinateSpace, Frame, JsWindow, Point, RationalScale, Rotation,
    WindowRole,
};

use super::{assert_roundtrip, rejection};

fn window_json() -> Value {
    json!({
        "id": "1",
        "frame": { "x": 0.0, "y": 0.0, "width": 10.0, "height": 10.0 },
        "isFocused": true
    })
}

#[test]
fn application_identity_wire_shape() {
    let full = ApplicationIdentity {
        wm_class: Some("Alacritty".to_owned()),
        bundle_id: Some("org.alacritty".to_owned()),
        process_name: Some("alacritty".to_owned()),
        app_user_model_id: Some("Alacritty.App".to_owned()),
        app_id: Some("org.alacritty.Alacritty".to_owned()),
    };
    assert_roundtrip(
        &full,
        json!({
            "wm_class": "Alacritty",
            "bundle_id": "org.alacritty",
            "process_name": "alacritty",
            "app_user_model_id": "Alacritty.App",
            "app_id": "org.alacritty.Alacritty",
        }),
    );

    let partial = ApplicationIdentity {
        wm_class: Some("alacritty".to_owned()),
        ..ApplicationIdentity::default()
    };
    assert_roundtrip(&partial, json!({ "wm_class": "alacritty" }));
}

#[test]
fn application_identity_rejects_unknown_fields() {
    let message = rejection::<ApplicationIdentity>(json!({
        "wm_class": "firefox",
        "unknownExtra": true
    }));
    assert!(message.contains("unknown field"), "{message}");
}

#[test]
fn window_role_wire_forms() {
    let cases = [
        (WindowRole::Normal, "normal"),
        (WindowRole::Dialog, "dialog"),
        (WindowRole::Modal, "modal"),
        (WindowRole::Desktop, "desktop"),
        (WindowRole::Dock, "dock"),
        (WindowRole::Splash, "splash"),
    ];
    for (role, wire) in cases {
        assert_roundtrip(&role, json!(wire));
    }
    rejection::<WindowRole>(json!("super_window"));
}

#[test]
fn rotation_wire_forms() {
    let cases = [
        (Rotation::Normal, "normal"),
        (Rotation::Rotate90, "rotate90"),
        (Rotation::Rotate180, "rotate180"),
        (Rotation::Rotate270, "rotate270"),
    ];
    for (rotation, wire) in cases {
        assert_roundtrip(&rotation, json!(wire));
    }
}

#[test]
fn coordinate_space_wire_shape() {
    let space = CoordinateSpace {
        origin: Point { x: 10, y: 20 },
        scale: RationalScale {
            numerator: 2,
            denominator: 1,
        },
        rotation: Some(Rotation::Rotate180),
    };
    assert_roundtrip(
        &space,
        json!({
            "origin": { "x": 10, "y": 20 },
            "scale": { "numerator": 2, "denominator": 1 },
            "rotation": "rotate180",
        }),
    );
}

#[test]
fn coordinate_space_without_rotation_has_no_rotation_key() {
    let space = CoordinateSpace {
        origin: Point { x: 0, y: 0 },
        scale: RationalScale {
            numerator: 3,
            denominator: 2,
        },
        rotation: None,
    };
    assert_roundtrip(
        &space,
        json!({
            "origin": { "x": 0, "y": 0 },
            "scale": { "numerator": 3, "denominator": 2 },
        }),
    );
}

#[test]
fn coordinate_space_requires_origin_and_scale() {
    for missing in ["origin", "scale"] {
        let mut raw = json!({
            "origin": { "x": 0, "y": 0 },
            "scale": { "numerator": 1, "denominator": 1 },
            "rotation": "normal"
        });
        raw.as_object_mut().unwrap().remove(missing);
        rejection::<CoordinateSpace>(raw);
    }
}

#[test]
fn coordinate_space_rejects_unknown_fields_in_every_part() {
    for part in ["", "/origin", "/scale"] {
        let mut raw = json!({
            "origin": { "x": 0, "y": 0 },
            "scale": { "numerator": 1, "denominator": 1 },
            "rotation": "normal"
        });
        raw.pointer_mut(part).unwrap()["extra"] = json!(1);
        let message = rejection::<CoordinateSpace>(raw);
        assert!(message.contains("unknown field"), "{part}: {message}");
    }
}

#[test]
fn js_window_roundtrip_vectors() {
    let plain = |id: &str, x: f64, is_focused: bool| JsWindow {
        id: id.to_owned(),
        application_identity: None,
        window_role: None,
        coordinate_space: None,
        frame: Frame::new(x, 0.0, 500.0, 400.0),
        is_focused,
    };
    assert_roundtrip(
        &plain("101", 0.0, true),
        json!({
            "id": "101",
            "frame": { "x": 0.0, "y": 0.0, "width": 500.0, "height": 400.0 },
            "isFocused": true,
        }),
    );
    assert_roundtrip(
        &plain("win-opaque-identifier", 500.0, false),
        json!({
            "id": "win-opaque-identifier",
            "frame": { "x": 500.0, "y": 0.0, "width": 500.0, "height": 400.0 },
            "isFocused": false,
        }),
    );
}

#[test]
fn js_window_identity_metadata_roundtrips() {
    let mut value = window_json();
    value["applicationIdentity"] =
        json!({ "wm_class": "Firefox", "bundle_id": "org.mozilla.firefox" });
    value["windowRole"] = json!("dialog");
    value["coordinateSpace"] = json!({
        "origin": { "x": -1920, "y": 0 },
        "scale": { "numerator": 3, "denominator": 2 },
        "rotation": "rotate90"
    });
    let window: JsWindow = serde_json::from_value(value.clone()).expect("metadata parses");
    assert_roundtrip(&window, value);
}

#[test]
fn js_window_rejects_unknown_fields() {
    // `appId` and `role` are derived by the worker for the script, never sent.
    // `is_focused` is the snake_case spelling of a camelCase key.
    for key in ["title", "appId", "role", "app_id", "is_focused"] {
        let mut raw = window_json();
        raw[key] = json!("x");
        let message = rejection::<JsWindow>(raw);
        assert!(
            message.contains(&format!("unknown field `{key}`")),
            "{key}: {message}"
        );
    }
}
