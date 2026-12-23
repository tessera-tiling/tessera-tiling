// SPDX-License-Identifier: Elastic-2.0
//! Native target integration tests for the QuickJS layout worker engine.
//!
//! Validates:
//! 1. Window identity (`app_id`, `appId`, `role`) reaches the script.
//! 2. Parity of layout state and response serialization with protocol contracts.

use serde_json::json;
use tessera_protocol::request::{LayoutChange, LayoutOperation, LayoutRequest};
use tessera_protocol::response::LayoutErrorCode;
use tessera_worker::engine::LayoutEngine;

use crate::builders::{screen_of, window_at};
use crate::request::make_eval_request;

#[test]
fn script_sees_application_identity_app_id_without_wm_class() {
    use tessera_protocol::request::ApplicationIdentity;
    // The wire shape the app builds for an app_id backend (KWin/GNOME).
    let mut window = window_at("w1", 0.0, 0.0, 100.0, 100.0);
    window.application_identity = Some(ApplicationIdentity {
        app_id: Some("org.kde.konsole".to_owned()),
        ..ApplicationIdentity::default()
    });
    let source = r#"
function layout() {
  return {
    getFrameAssignments: function (windows, screenFrame) {
      var identity = windows[0].applicationIdentity;
      if (identity.app_id !== "org.kde.konsole" || identity.wm_class !== undefined) {
        throw new Error("unexpected identity " + JSON.stringify(identity));
      }
      var assignments = {};
      assignments[windows[0].id] = { x: 0, y: 0, width: screenFrame.width, height: screenFrame.height };
      return assignments;
    }
  };
}
"#;
    let response = LayoutEngine::new().evaluate(&make_eval_request(
        source,
        vec![window],
        screen_of(800.0, 600.0),
        None,
        1_000,
    ));
    assert!(response.error.is_none(), "{:?}", response.error);
    assert_eq!(response.assignments.expect("assignments").len(), 1);
}

/// `appId` and `role` are the documented script shorthands; the wire carries
/// only the identity and the role they are derived from.
#[test]
fn script_sees_app_id_and_role_derived_from_the_wire_fields() {
    use tessera_protocol::request::{ApplicationIdentity, WindowRole};
    let mut window = window_at("w1", 0.0, 0.0, 100.0, 100.0);
    window.application_identity = Some(ApplicationIdentity {
        bundle_id: Some("com.apple.Safari".to_owned()),
        app_id: Some("later".to_owned()),
        ..ApplicationIdentity::default()
    });
    window.window_role = Some(WindowRole::Dialog);
    let source = r#"
function layout() {
  return {
    getFrameAssignments: function (windows, screenFrame) {
      if (windows[0].appId !== "com.apple.Safari" || windows[0].role !== "dialog") {
        throw new Error("unexpected " + JSON.stringify(windows[0]));
      }
      var assignments = {};
      assignments[windows[0].id] = { x: 0, y: 0, width: screenFrame.width, height: screenFrame.height };
      return assignments;
    }
  };
}
"#;
    let response = LayoutEngine::new().evaluate(&make_eval_request(
        source,
        vec![window],
        screen_of(800.0, 600.0),
        None,
        1_000,
    ));
    assert!(response.error.is_none(), "{:?}", response.error);
}

#[test]
fn layout_state_and_protocol_contract_serialization_roundtrip() {
    let mut engine = LayoutEngine::new();
    let screen = screen_of(1280.0, 720.0);

    let source = r#"
    function layout() {
      return {
        name: "stateful-master",
        extends: "tall",
        initialState: { splitRatio: 0.5 },
        commands: {
          widen: {
            updateState: function (state, focused) {
              var s = state || { splitRatio: 0.5 };
              return { splitRatio: Math.min(0.9, s.splitRatio + 0.1), focused: focused };
            }
          }
        },
        updateWithChange: function (change, state) {
          var s = state || { splitRatio: 0.5 };
          if (change && change.type === "add") {
            return { splitRatio: Math.min(0.95, s.splitRatio + 0.15) };
          }
          return s;
        },
        getFrameAssignments: function (windows, screenFrame, state) {
          var ratio = state ? state.splitRatio : 0.5;
          var leftWidth = screenFrame.width * ratio;
          var result = {};
          if (windows.length > 0) {
            result[windows[0].id] = { x: 0, y: 0, width: leftWidth, height: screenFrame.height };
          }
          return result;
        }
      };
    }
    "#;

    // Operation 1: Describe
    let describe_req = LayoutRequest {
        operation: LayoutOperation::Describe,
        ..make_eval_request(source, vec![], screen, None, 1_000)
    };
    let describe_res = engine.evaluate(&describe_req);
    assert!(describe_res.error.is_none());
    assert_eq!(describe_res.extends.as_deref(), Some("tall"));
    assert_eq!(describe_res.commands, vec!["widen"]);
    assert_eq!(describe_res.state, Some(json!({ "splitRatio": 0.5 })));

    // Operation 2: Command
    let command_req = LayoutRequest {
        operation: LayoutOperation::Command {
            command: "widen".to_owned(),
            focused_window: Some("w1".to_owned()),
        },
        ..make_eval_request(
            source,
            vec![],
            screen,
            Some(json!({ "splitRatio": 0.5 })),
            1_000,
        )
    };
    let command_res = engine.evaluate(&command_req);
    assert!(command_res.error.is_none());
    assert_eq!(
        command_res.state,
        Some(json!({ "splitRatio": 0.6, "focused": "w1" }))
    );

    // Operation 3: Change
    let change_req = LayoutRequest {
        operation: LayoutOperation::Change {
            change: LayoutChange::Add {
                window_id: Some("w2".to_owned()),
            },
        },
        ..make_eval_request(
            source,
            vec![],
            screen,
            Some(json!({ "splitRatio": 0.6 })),
            1_000,
        )
    };
    let change_res = engine.evaluate(&change_req);
    assert!(change_res.error.is_none());
    assert_eq!(change_res.state, Some(json!({ "splitRatio": 0.75 })));

    // Operation 4: Evaluate with updated state
    // When extends is declared, missing extended_frames produces UnsupportedOperation error
    let eval_req_missing_ext = make_eval_request(
        source,
        vec![window_at("w1", 0.0, 0.0, 100.0, 100.0)],
        screen,
        Some(json!({ "splitRatio": 0.75 })),
        1_000,
    );
    let res_missing_ext = engine.evaluate(&eval_req_missing_ext);
    assert_eq!(
        res_missing_ext.error.expect("error expected").code,
        LayoutErrorCode::UnsupportedOperation
    );

    // Providing extended_frames allows evaluation to succeed
    let eval_req = LayoutRequest {
        extended_frames: Some(vec![window_at("w1", 0.0, 0.0, 100.0, 100.0)]),
        ..make_eval_request(
            source,
            vec![window_at("w1", 0.0, 0.0, 100.0, 100.0)],
            screen,
            Some(json!({ "splitRatio": 0.75 })),
            1_000,
        )
    };
    let eval_res = engine.evaluate(&eval_req);
    assert!(eval_res.error.is_none());
    let assignments = eval_res.assignments.as_ref().expect("assignments");
    let w1_frame = assignments.get("w1").expect("w1 frame");
    assert_eq!(w1_frame.width, 1280.0 * 0.75);
}
