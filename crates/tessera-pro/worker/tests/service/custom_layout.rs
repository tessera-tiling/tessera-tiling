// SPDX-License-Identifier: Elastic-2.0
//! Behavioral tests for the sandboxed QuickJS custom-layout worker.
//!
//! Every test talks to the real `tessera-layout-worker` sidecar through the
//! versioned protocol. Deadlines are short so the suite stays fast.

use std::time::Duration;

use serde_json::{Value, json};
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::request::{
    Frame, JsWindow, LayoutChange, LayoutOperation, LayoutRequest, UnconstrainedDimension,
};
use tessera_worker::{CustomLayoutError, placements};

use crate::builders::{screen_of, window_100x100, window_at};
use crate::request::DEADLINE;
use crate::service::{placement, service};

// Timing is the subject only of the infinite-loop test: keep the interrupt small.
const INTERRUPT: Duration = Duration::from_millis(200);

fn screen() -> Frame {
    screen_of(1000.0, 800.0)
}

fn request(source: &str, windows: Vec<JsWindow>, state: Option<Value>) -> LayoutRequest {
    crate::request::request(source, windows, screen(), state)
}

const GRID: &str = r#"
function layout() {
  return {
    name: "grid",
    getFrameAssignments: function (windows, screenFrame, state) {
      var result = {};
      result[windows[0].id] = { x: 0, y: 0, width: 500, height: 800 };
      result[windows[1].id] = { x: 500, y: 0, width: 500, height: 800 };
      return result;
    }
  };
}
"#;

#[test]
fn exact_coordinates_from_custom_layout() {
    let service = service();
    let windows = vec![
        window_at("10", 5.0, 5.0, 100.0, 100.0),
        window_at("11", 105.0, 5.0, 100.0, 100.0),
    ];
    let request = request(GRID, windows, None);

    let response = service
        .evaluate(request.clone(), DEADLINE)
        .expect("layout evaluates");

    assert_eq!(response.protocol_version, PROTOCOL_VERSION);
    let placements = placements(&request, &response).expect("assignments convert");
    assert_eq!(
        placements,
        vec![
            placement(10, 0, 0, 500, 800),
            placement(11, 500, 0, 500, 800),
        ]
    );
}

#[test]
fn js_context_state_persists_across_evaluations() {
    let service = service();
    let source = r#"
var evaluations = 0;
function layout() {
  return {
    getFrameAssignments: function (windows, screenFrame, state) {
      var x = evaluations * 10;
      evaluations += 1;
      var result = {};
      result[windows[0].id] = { x: x, y: 0, width: 100, height: 100 };
      return result;
    }
  };
}
"#;
    let windows = vec![window_100x100("1")];

    let request = request(source, windows, None);
    let first = service
        .evaluate(request.clone(), DEADLINE)
        .expect("first evaluation");
    let second = service
        .evaluate(request.clone(), DEADLINE)
        .expect("second evaluation");

    let first = placements(&request, &first).expect("first converts");
    let second = placements(&request, &second).expect("second converts");
    assert_eq!(first, vec![placement(1, 0, 0, 100, 100)]);
    assert_eq!(second, vec![placement(1, 10, 0, 100, 100)]);
}

#[test]
fn change_event_and_command_update_returned_state() {
    let service = service();
    let source = r#"
function layout() {
  return {
    name: "stateful",
    initialState: { count: 0 },
    commands: {
      increment: {
        updateState: function (state, focusedWindowID) {
          return { count: state.count + 1, focused: focusedWindowID };
        }
      },
      expandMain: {
        updateState: function (state) {
          return result(state);
        }
      }
    },
    getFrameAssignments: function (windows, screenFrame, state) {
      var result = {};
      result[windows[0].id] = { x: 0, y: 0, width: 1000, height: 800 };
      return result;
    },
    updateWithChange: function (change, state) {
      if (change.type === "add") {
        return { count: state.count + 1, added: change.windowID };
      }
      return state;
    },
  };
}
function result(state) { return state; }
"#;
    let windows = vec![window_100x100("7")];
    let evaluate = service
        .evaluate(request(source, windows.clone(), None), DEADLINE)
        .expect("initial evaluation");

    assert_eq!(evaluate.state, Some(json!({ "count": 0 })));
    assert!(evaluate.commands.iter().any(|name| name == "increment"));

    let mut change = request(source, windows.clone(), Some(json!({ "count": 0 })));
    change.operation = LayoutOperation::Change {
        change: LayoutChange::Add {
            window_id: Some("7".to_owned()),
        },
    };
    let changed = service.evaluate(change, DEADLINE).expect("change applies");
    assert_eq!(changed.state, Some(json!({ "count": 1, "added": "7" })));

    let mut command = request(source, windows, Some(json!({ "count": 1, "added": "7" })));
    command.operation = LayoutOperation::Command {
        command: "increment".to_owned(),
        focused_window: Some("7".to_owned()),
    };
    let commanded = service
        .evaluate(command, DEADLINE)
        .expect("command applies");
    assert_eq!(commanded.state, Some(json!({ "count": 2, "focused": "7" })));
}

#[test]
fn malformed_geometry_is_rejected_without_panicking() {
    let service = service();
    let windows = vec![window_100x100("1")];

    for bad in [
        "{ x: 0, y: 0, width: -5, height: 100 }",
        "{ x: 0, y: 0, width: 0, height: 100 }",
        "{ x: 5000, y: 0, width: 100, height: 100 }",
        "{ x: 0, y: 0, width: 1e30, height: 100 }",
    ] {
        let source = format!(
            "function layout() {{ return {{ getFrameAssignments: function (windows) {{
                var result = {{}};
                result[windows[0].id] = {bad};
                return result;
            }} }}; }}"
        );
        let error = service
            .evaluate(request(&source, windows.clone(), None), DEADLINE)
            .expect_err("malformed geometry must be rejected");
        assert!(
            matches!(error, CustomLayoutError::InvalidGeometry { .. }),
            "unexpected error: {error:?}"
        );
    }

    // The service survives a rejected layout and still evaluates valid scripts.
    let valid_windows = vec![
        window_100x100("1"),
        window_at("2", 100.0, 0.0, 100.0, 100.0),
    ];
    let response = service
        .evaluate(request(GRID, valid_windows, None), DEADLINE)
        .expect("valid layout still evaluates");
    assert!(response.error.is_none());
}

#[test]
fn host_globals_and_module_loader_are_absent() {
    let service = service();
    let source = r#"
function probe(name) {
  return typeof globalThis[name];
}
function layout() {
  return {
    initialState: {
      require: probe("require"),
      process: probe("process"),
      module: probe("module"),
      exports: probe("exports"),
      fs: probe("fs"),
      fetch: probe("fetch"),
      XMLHttpRequest: probe("XMLHttpRequest"),
      WebSocket: probe("WebSocket"),
      Worker: probe("Worker"),
      std: probe("std"),
      os: probe("os"),
      evalEscape: Function("return typeof require")()
    },
    getFrameAssignments: function (windows) {
      var result = {};
      result[windows[0].id] = { x: 0, y: 0, width: 1000, height: 800 };
      return result;
    }
  };
}
"#;
    let windows = vec![window_100x100("1")];
    let response = service
        .evaluate(request(source, windows, None), DEADLINE)
        .expect("layout evaluates");

    let state = response.state.expect("initial state is returned");
    for (name, value) in state.as_object().expect("state is an object") {
        assert_eq!(
            value,
            &Value::String("undefined".to_owned()),
            "host global `{name}` leaked into the sandbox"
        );
    }
}

#[test]
fn infinite_loop_is_interrupted_then_fresh_worker_succeeds() {
    let service = service();
    let windows = vec![window_100x100("1")];
    let looping = r#"
function layout() {
  return {
    getFrameAssignments: function () {
      while (true) {}
    }
  };
}
"#;

    let mut looping_request = request(looping, windows.clone(), None);
    looping_request.timeout_ms = INTERRUPT.as_millis() as u64;
    let error = service
        .evaluate(looping_request, INTERRUPT)
        .expect_err("infinite loop must be interrupted");

    assert!(
        matches!(error, CustomLayoutError::DeadlineExceeded { .. }),
        "unexpected error: {error:?}"
    );

    // After a deadline miss the sidecar is replaced; a fresh JS context must
    // evaluate and produce the exact same coordinates as a cold worker.
    let source = r#"
var evaluations = 0;
function layout() {
  return {
    getFrameAssignments: function (windows) {
      var x = evaluations * 10;
      evaluations += 1;
      var result = {};
      result[windows[0].id] = { x: x, y: 0, width: 100, height: 100 };
      return result;
    }
  };
}
"#;
    let fresh = request(source, windows, None);
    let response = service
        .evaluate(fresh.clone(), DEADLINE)
        .expect("fresh worker evaluates");
    assert_eq!(
        placements(&fresh, &response).expect("assignments convert"),
        vec![placement(1, 0, 0, 100, 100)]
    );
}

#[test]
fn optional_frame_metadata_is_accepted() {
    let service = service();
    let source = r#"
function layout() {
  return {
    getFrameAssignments: function (windows) {
      var result = {};
      result[windows[0].id] = {
        x: 0, y: 0, width: 100, height: 100,
        isMain: false, unconstrainedDimension: "vertical"
      };
      return result;
    }
  };
}
"#;
    let windows = vec![window_100x100("1")];
    let response = service
        .evaluate(request(source, windows, None), DEADLINE)
        .expect("layout evaluates");
    let frame = response
        .assignments
        .as_ref()
        .and_then(|assignments| assignments.get("1"))
        .expect("assignment exists");
    assert_eq!(frame.is_main, Some(false));
    assert_eq!(
        frame.unconstrained_dimension,
        Some(UnconstrainedDimension::Vertical)
    );
}

#[test]
fn two_columns_fixture_produces_expected_frames() {
    let service = service();
    let windows = vec![
        window_at("1", 0.0, 0.0, 100.0, 100.0),
        window_at("2", 100.0, 0.0, 100.0, 100.0),
        window_at("3", 200.0, 0.0, 100.0, 100.0),
    ];
    let mut request = request(include_str!("fixtures/two-columns.js"), windows, None);
    // Odd width: columns split 960/960 around the 1 px gap.
    request.screen_frame = screen_of(1921.0, 1080.0);

    let response = service
        .evaluate(request.clone(), DEADLINE)
        .expect("two-column fixture evaluates");

    assert_eq!(
        placements(&request, &response).expect("assignments convert"),
        vec![
            placement(1, 0, 0, 960, 1080),
            placement(2, 961, 0, 960, 540),
            placement(3, 961, 540, 960, 540),
        ]
    );
}
