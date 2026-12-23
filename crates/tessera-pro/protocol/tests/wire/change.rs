// SPDX-License-Identifier: Elastic-2.0
//! `LayoutChange` (wire and JavaScript bridge forms) and `LayoutOperation`.

use serde_json::json;
use tessera_protocol::request::{LayoutChange, LayoutOperation};

use super::{assert_roundtrip, rejection};

#[test]
fn layout_change_wire_and_js_bridge_forms() {
    let id = || Some("w1".to_owned());
    // (change, wire form, documented `updateWithChange` JavaScript object without `change`)
    let table = [
        (
            LayoutChange::Add { window_id: id() },
            json!({ "kind": "add", "window_id": "w1" }),
            json!({ "type": "add", "windowID": "w1" }),
        ),
        (
            LayoutChange::Add { window_id: None },
            json!({ "kind": "add", "window_id": null }),
            json!({ "type": "add", "windowID": null }),
        ),
        (
            LayoutChange::Remove { window_id: id() },
            json!({ "kind": "remove", "window_id": "w1" }),
            json!({ "type": "remove", "windowID": "w1" }),
        ),
        (
            LayoutChange::Remove { window_id: None },
            json!({ "kind": "remove", "window_id": null }),
            json!({ "type": "remove", "windowID": null }),
        ),
        (
            LayoutChange::FocusChanged { window_id: id() },
            json!({ "kind": "focus_changed", "window_id": "w1" }),
            json!({ "type": "focus_changed", "windowID": "w1" }),
        ),
        (
            LayoutChange::FocusChanged { window_id: None },
            json!({ "kind": "focus_changed", "window_id": null }),
            json!({ "type": "focus_changed", "windowID": null }),
        ),
        (
            LayoutChange::SpaceChange,
            json!({ "kind": "space_change" }),
            json!({ "type": "space_change" }),
        ),
        (
            LayoutChange::LayoutChange,
            json!({ "kind": "layout_change" }),
            json!({ "type": "layout_change" }),
        ),
    ];

    for (change, wire, mut js) in table {
        assert_roundtrip(&change, wire);
        js["change"] = js["type"].clone();
        assert_eq!(change.to_js_object(), js, "JS object for {change:?}");
    }
}

#[test]
fn layout_change_rejects_unknown_fields_and_kinds() {
    let unknown_fields = [
        json!({ "kind": "add", "window_id": "1", "unexpected": "prop" }),
        json!({ "kind": "add", "windowId": "1" }),
        json!({ "kind": "add", "windowID": "1" }),
    ];
    for raw in unknown_fields {
        let message = rejection::<LayoutChange>(raw.clone());
        assert!(message.contains("unknown field"), "{raw}: {message}");
    }

    let message = rejection::<LayoutChange>(json!({ "kind": "window_minimized" }));
    assert!(message.contains("unknown variant"), "{message}");
}

#[test]
fn unit_variants_of_internally_tagged_enums_ignore_extra_fields() {
    // Documented exception to `deny_unknown_fields` (lib.rs, request.rs): serde
    // drains the map of an internally tagged unit variant with `IgnoredAny`.
    // Harmless while PROTOCOL_VERSION must match exactly. If a serde upgrade
    // starts rejecting these, this test fails and the exception can be dropped.
    let op: LayoutOperation = serde_json::from_str(r#"{"kind":"evaluate","extra":1}"#)
        .expect("unit variant tolerates extra fields");
    assert_eq!(op, LayoutOperation::Evaluate);
    let change: LayoutChange = serde_json::from_str(r#"{"kind":"space_change","window_id":"1"}"#)
        .expect("unit variant tolerates extra fields");
    assert_eq!(change, LayoutChange::SpaceChange);
}

#[test]
fn layout_operation_roundtrip_vectors() {
    let vectors = [
        (LayoutOperation::Evaluate, json!({ "kind": "evaluate" })),
        (LayoutOperation::Describe, json!({ "kind": "describe" })),
        (
            LayoutOperation::Change {
                change: LayoutChange::FocusChanged {
                    window_id: Some("focused-win".to_owned()),
                },
            },
            json!({
                "kind": "change",
                "change": { "kind": "focus_changed", "window_id": "focused-win" }
            }),
        ),
        (
            LayoutOperation::Command {
                command: "expand-main".to_owned(),
                focused_window: Some("win-1".to_owned()),
            },
            json!({
                "kind": "command",
                "command": "expand-main",
                "focused_window": "win-1"
            }),
        ),
        (
            LayoutOperation::Command {
                command: "shrink-main".to_owned(),
                focused_window: None,
            },
            json!({
                "kind": "command",
                "command": "shrink-main",
                "focused_window": null
            }),
        ),
    ];
    for (operation, wire) in vectors {
        assert_roundtrip(&operation, wire);
    }
}

#[test]
fn layout_operation_rejects_unknown_fields_and_kinds() {
    let unknown_fields = [
        json!({ "kind": "command", "command": "cmd", "focusedWindow": "1" }),
        json!({ "kind": "command", "command": "cmd", "focused_window": null, "extra": 123 }),
        json!({ "kind": "change", "change": { "kind": "space_change" }, "extra": 123 }),
    ];
    for raw in unknown_fields {
        let message = rejection::<LayoutOperation>(raw.clone());
        assert!(message.contains("unknown field"), "{raw}: {message}");
    }

    let unknown_kinds = [
        json!({ "kind": "recommendMainPaneRatio", "ratio": 0.5 }),
        json!({ "kind": "Evaluate" }),
        json!({ "kind": "non_existent_op" }),
    ];
    for raw in unknown_kinds {
        let message = rejection::<LayoutOperation>(raw.clone());
        assert!(message.contains("unknown variant"), "{raw}: {message}");
    }
}

#[test]
fn version_four_rejects_retired_operations_and_changes() {
    assert!(
        serde_json::from_value::<LayoutOperation>(
            json!({"kind":"recommend_main_pane_ratio", "ratio":0.5})
        )
        .is_err()
    );
    for kind in [
        "window_swap",
        "application_activate",
        "application_deactivate",
        "tab_change",
        "unknown",
        "none",
    ] {
        assert!(
            serde_json::from_value::<LayoutChange>(json!({"kind":kind})).is_err(),
            "{kind}"
        );
    }
    assert_eq!(tessera_protocol::PROTOCOL_VERSION, 4);
}
