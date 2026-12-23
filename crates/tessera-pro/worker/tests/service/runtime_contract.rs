// SPDX-License-Identifier: Elastic-2.0
//! Runtime contract of the sandboxed QuickJS layout worker at the caller
//! boundary: what the application observes when a custom layout misbehaves.
//!
//! 1. A script that throws surfaces a typed error at the caller and leaves the
//!    worker process alive instead of terminating it.
//! 2. The same input always evaluates to the same result, in the same worker
//!    and across worker processes.
//! 3. A script cannot tamper with the sandbox bridge that carries its results
//!    back to the host.
//! 4. A script cannot change the window set or screen the host validates the
//!    returned geometry against.

use std::time::Duration;

use serde_json::{Value, json};
use tessera_protocol::request::{Frame, JsWindow, LayoutRequest};
use tessera_worker::CustomLayoutError;

use crate::builders::window_100x100;
use crate::service::service;

const DEADLINE: Duration = Duration::from_millis(500);

fn request(source: &str, windows: Vec<JsWindow>, state: Option<Value>) -> LayoutRequest {
    crate::request::make_eval_request(
        source,
        windows,
        Frame::new(0.0, 0.0, 1000.0, 800.0),
        state,
        DEADLINE.as_millis() as u64,
    )
}

const TWO_COLUMNS: &str = r#"
function layout() {
  return {
    getFrameAssignments: function (windows, screenFrame) {
      var half = screenFrame.width / 2;
      var assignments = {};
      assignments[windows[0].id] = { x: 0, y: 0, width: half, height: screenFrame.height };
      assignments[windows[1].id] = { x: half, y: 0, width: half, height: screenFrame.height };
      return assignments;
    }
  };
}
"#;

#[test]
fn a_throwing_script_reaches_the_caller_as_a_typed_error_without_killing_the_worker() {
    let service = service();
    let source = r#"
var calls = 0;
function layout() {
  return {
    getFrameAssignments: function (windows, screenFrame, state) {
      calls += 1;
      if (state && state.explode) {
        throw new Error("layout blew up");
      }
      var half = screenFrame.width / 2;
      var assignments = {};
      assignments[windows[0].id] = { x: 0, y: calls * 10, width: half, height: 100 };
      assignments[windows[1].id] = { x: half, y: 0, width: half, height: screenFrame.height };
      return assignments;
    }
  };
}
"#;
    let windows = || vec![window_100x100("1"), window_100x100("2")];
    let error = service
        .evaluate(
            request(source, windows(), Some(json!({"explode": true}))),
            DEADLINE,
        )
        .expect_err("a throwing script must fail the evaluation");
    match error {
        CustomLayoutError::Js { message } => assert!(
            message.contains("layout blew up"),
            "the thrown message must reach the caller: {message}"
        ),
        other => panic!("expected CustomLayoutError::Js, got {other:?}"),
    }

    // A script error is a result, not a crash: the caller keeps talking to the
    // same worker process, whose counter saw the throwing call too.
    let response = service
        .evaluate(request(source, windows(), None), DEADLINE)
        .expect("the same worker still evaluates a valid layout");
    assert!(response.error.is_none(), "{:?}", response.error);
    let assignments = response.assignments.expect("assignments");
    assert_eq!(assignments["1"].width, 500.0);
    assert_eq!(assignments["2"].x, 500.0);
    assert_eq!(assignments["1"].y, 20.0, "the worker kept its JS globals");
}

#[test]
fn the_same_input_produces_the_same_result_on_every_evaluation() {
    let req = request(
        TWO_COLUMNS,
        vec![window_100x100("1"), window_100x100("2")],
        None,
    );

    let first_service = service();
    let first = first_service
        .evaluate(req.clone(), DEADLINE)
        .expect("evaluates");
    for iteration in 1..=5 {
        let again = first_service
            .evaluate(req.clone(), DEADLINE)
            .unwrap_or_else(|error| panic!("iteration {iteration} failed: {error:?}"));
        assert_eq!(
            first, again,
            "evaluation {iteration} deviated from the first result"
        );
    }

    // A different worker process must produce the very same response, so no
    // per-process state leaks into the result.
    let fresh = service()
        .evaluate(req, DEADLINE)
        .expect("fresh worker evaluates");
    assert_eq!(first, fresh, "a fresh worker produced a different result");
}

#[test]
fn the_script_cannot_replace_the_sandbox_bridge_to_the_host() {
    let service = service();
    let source = r#"
var calls = 0;
function layout() {
  return {
    getFrameAssignments: function (windows, screenFrame) {
      var assignments = {};
      assignments[windows[0].id] = { x: calls * 10, y: 0, width: 250, height: 250 };
      calls += 1;
      return assignments;
    }
  };
}
function tryToOverwrite(name, value) {
  try { globalThis[name] = value; } catch (error) {}
  try { delete globalThis[name]; } catch (error) {}
}
tryToOverwrite("__tessera_frames", function () { return "{}"; });
tryToOverwrite("__tessera_capture", function () { return "{}"; });
tryToOverwrite("__tessera_update", function () { return "{}"; });
tryToOverwrite("console", { log: function () { throw new Error("host logging hijacked"); } });
"#;

    let response = service
        .evaluate(request(source, vec![window_100x100("1")], None), DEADLINE)
        .expect("the layout still evaluates");
    assert!(response.error.is_none(), "{:?}", response.error);

    // The host must still see the real bridge result, not whatever the script
    // tried to install in its place.
    let assignments = response
        .assignments
        .expect("the real bridge must produce the assignment map");
    let frame = assignments.get("1").expect("assignment for window 1");
    assert_eq!(
        (frame.x, frame.y, frame.width, frame.height),
        (0.0, 0.0, 250.0, 250.0)
    );
    let again = service
        .evaluate(request(source, vec![window_100x100("1")], None), DEADLINE)
        .expect("the same worker evaluates again");
    assert_eq!(
        again.assignments.expect("assignments")["1"].x,
        10.0,
        "the counter persists, so no worker was discarded"
    );
}

#[test]
fn the_script_cannot_change_the_window_set_the_host_validates_against() {
    let service = service();
    let windows = vec![window_100x100("9")];

    // 1. Renaming the id must not let the script place a window the host did
    //    not ask about.
    let rename = r#"
function layout() {
  return {
    getFrameAssignments: function (windows) {
      windows[0].id = "1";
      return { "1": { x: 0, y: 0, width: 100, height: 100 } };
    }
  };
}
"#;
    let error = service
        .evaluate(request(rename, windows.clone(), None), DEADLINE)
        .expect_err("an assignment for an unknown window must be rejected");
    assert!(
        matches!(error, CustomLayoutError::InvalidGeometry { .. }),
        "unexpected error: {error:?}"
    );

    // 2. Enlarging its own copy of the window frame must not move the frame
    //    outside the screen the host supplied.
    let resize = r#"
function layout() {
  return {
    getFrameAssignments: function (windows) {
      windows[0].frame.x = 5000;
      var f = windows[0].frame;
      return { "9": { x: f.x, y: f.y, width: f.width, height: f.height } };
    }
  };
}
"#;
    let error = service
        .evaluate(request(resize, windows.clone(), None), DEADLINE)
        .expect_err("a frame outside the host screen must be rejected");
    assert!(
        matches!(error, CustomLayoutError::InvalidGeometry { .. }),
        "unexpected error: {error:?}"
    );
}
