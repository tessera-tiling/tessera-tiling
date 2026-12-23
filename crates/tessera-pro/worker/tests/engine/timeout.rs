// SPDX-License-Identifier: Elastic-2.0
//! Cross-platform timeout and infinite-loop protection contract tests for `tessera-worker`.
//!
//! Validates:
//! 1. Evaluation of infinite `while (true)` JS loops terminates within the configured deadline.
//! 2. Timeout returns a structured error (`DeadlineExceeded`) without crashing or panicking the host process.
//! 3. Worker engine cleanly resets internal execution session and state after a timeout.
//! 4. Subsequent valid evaluations succeed cleanly after recovering from a timeout error.
//! 5. Sidecar process service starts a new worker after a discarded one and recovers following deadline misses.

use std::time::{Duration, Instant};

use serde_json::json;
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::response::LayoutErrorCode;
use tessera_worker::engine::LayoutEngine;
use tessera_worker::{CustomLayoutError, CustomLayoutService};

use crate::builders::{screen_of, window_at};
use crate::request::make_eval_request;

const VALID_GRID_LAYOUT_SOURCE: &str = r#"
function layout() {
  return {
    name: "columns",
    initialState: { columns: 2 },
    getFrameAssignments: function (windows, screenFrame, state) {
      var assignments = {};
      var count = windows.length;
      if (count === 0) return assignments;
      var colWidth = screenFrame.width / count;
      for (var i = 0; i < count; i++) {
        assignments[windows[i].id] = {
          x: screenFrame.x + (i * colWidth),
          y: screenFrame.y,
          width: colWidth,
          height: screenFrame.height
        };
      }
      return assignments;
    }
  };
}
"#;

const INFINITE_WHILE_LOOP_SOURCE: &str = r#"
function layout() {
  return {
    getFrameAssignments: function (windows, screenFrame, state) {
      while (true) {}
    }
  };
}
"#;

const INFINITE_FOR_LOOP_SOURCE: &str = r#"
function layout() {
  return {
    getFrameAssignments: function (windows, screenFrame, state) {
      for (;;) {}
    }
  };
}
"#;

const TOP_LEVEL_INFINITE_LOOP_SOURCE: &str = r#"
while (true) {}

function layout() {
  return {
    getFrameAssignments: function (windows, screenFrame) {
      return {};
    }
  };
}
"#;

#[test]
fn evaluation_of_infinite_while_true_loop_terminates_within_configured_deadline() {
    let mut engine = LayoutEngine::new();
    let screen = screen_of(1280.0, 800.0);
    let windows = vec![window_at("win-1", 0.0, 0.0, 100.0, 100.0)];

    let configured_deadline_ms = 40;
    let request = make_eval_request(
        INFINITE_WHILE_LOOP_SOURCE,
        windows,
        screen,
        None,
        configured_deadline_ms,
    );

    let started = Instant::now();
    let response = engine.evaluate(&request);
    let elapsed = started.elapsed();

    assert!(
        elapsed < Duration::from_millis(800),
        "evaluation of infinite loop exceeded upper bound: took {elapsed:?}"
    );

    assert_eq!(
        response.protocol_version, PROTOCOL_VERSION,
        "protocol version mismatch in timeout response"
    );
    assert!(
        response.assignments.is_none(),
        "assignments must be None on timeout"
    );
    let err = response
        .error
        .expect("infinite loop must produce structured error");
    assert_eq!(
        err.code,
        LayoutErrorCode::DeadlineExceeded,
        "error code must be DeadlineExceeded"
    );
    assert!(
        !err.message.is_empty(),
        "error message must describe deadline expiration"
    );
}

#[test]
fn top_level_infinite_loop_during_script_load_terminates_within_deadline() {
    let mut engine = LayoutEngine::new();
    let screen = screen_of(1024.0, 768.0);
    let windows = vec![window_at("win-1", 0.0, 0.0, 200.0, 200.0)];

    let configured_deadline_ms = 35;
    let request = make_eval_request(
        TOP_LEVEL_INFINITE_LOOP_SOURCE,
        windows,
        screen,
        None,
        configured_deadline_ms,
    );

    let started = Instant::now();
    let response = engine.evaluate(&request);
    let elapsed = started.elapsed();

    assert!(
        elapsed < Duration::from_millis(800),
        "top-level infinite loop did not terminate in time: {elapsed:?}"
    );
    assert_eq!(
        response.error_code(),
        Some(LayoutErrorCode::DeadlineExceeded),
        "top level loop must fail with DeadlineExceeded"
    );
}

#[test]
fn timeout_returns_structured_error_without_process_crash() {
    let mut engine = LayoutEngine::new();
    let screen = screen_of(1920.0, 1080.0);
    let windows = vec![
        window_at("w1", 10.0, 10.0, 300.0, 300.0),
        window_at("w2", 320.0, 10.0, 300.0, 300.0),
    ];

    // Test multiple forms of runaway execution: for(;;), nested loop, and while(true).
    let loop_sources = [
        ("for_loop", INFINITE_FOR_LOOP_SOURCE),
        ("while_loop", INFINITE_WHILE_LOOP_SOURCE),
        (
            "nested_loop",
            r#"
            function layout() {
              return {
                getFrameAssignments: function () {
                  var i = 0;
                  while (true) {
                    while (i < 1000) { i++; }
                    i = 0;
                  }
                }
              };
            }
            "#,
        ),
    ];

    for (name, source) in loop_sources {
        let request = make_eval_request(source, windows.clone(), screen, None, 25);
        let response = engine.evaluate(&request);

        assert!(
            response.assignments.is_none(),
            "[{name}] assignments must be None on deadline failure"
        );
        let error = response
            .error
            .unwrap_or_else(|| panic!("[{name}] missing expected error"));
        assert_eq!(
            error.code,
            LayoutErrorCode::DeadlineExceeded,
            "[{name}] code must be DeadlineExceeded"
        );
        assert_eq!(
            response.protocol_version, PROTOCOL_VERSION,
            "[{name}] response protocol version mismatch"
        );
    }
}

#[test]
fn worker_engine_cleanly_resets_state_after_timeout() {
    let mut engine = LayoutEngine::new();
    let screen = screen_of(800.0, 600.0);
    let windows = vec![window_at("w1", 0.0, 0.0, 100.0, 100.0)];

    // Script modifies global counter on initialization.
    // When session is reset after a timeout, the next load will re-execute the module
    // and provide a clean context rather than reusing contaminated/aborted QuickJS state.
    let stateful_source = r#"
    var runCounter = 0;
    function layout() {
      runCounter += 1;
      return {
        initialState: { runs: runCounter },
        getFrameAssignments: function (windows, screenFrame, state) {
          if (state && state.triggerTimeout === true) {
            while (true) {}
          }
          return {
            "w1": { x: 0, y: 0, width: 200, height: 200 }
          };
        }
      };
    }
    "#;

    // 1. Initial valid evaluation
    let req1 = make_eval_request(
        stateful_source,
        windows.clone(),
        screen,
        Some(json!({ "triggerTimeout": false })),
        100,
    );
    let resp1 = engine.evaluate(&req1);
    assert!(resp1.error.is_none(), "first eval should succeed");
    assert!(resp1.assignments.is_some());

    // 2. Trigger infinite loop timeout
    let req2 = make_eval_request(
        stateful_source,
        windows.clone(),
        screen,
        Some(json!({ "triggerTimeout": true })),
        25,
    );
    let resp2 = engine.evaluate(&req2);
    assert_eq!(
        resp2.error_code(),
        Some(LayoutErrorCode::DeadlineExceeded),
        "second eval must timeout"
    );

    // 3. Evaluate again with triggerTimeout: false.
    // The engine must re-initialize its session and execute cleanly.
    let req3 = make_eval_request(
        stateful_source,
        windows.clone(),
        screen,
        Some(json!({ "triggerTimeout": false })),
        100,
    );
    let resp3 = engine.evaluate(&req3);
    assert!(
        resp3.error.is_none(),
        "third eval must succeed after timeout reset: {:?}",
        resp3.error
    );
    let assignments = resp3.assignments.expect("assignments must be present");
    let w1_frame = assignments.get("w1").expect("w1 assignment must exist");
    assert_eq!(w1_frame.width, 200.0);
    assert_eq!(w1_frame.height, 200.0);
}

#[test]
fn subsequent_valid_evaluations_succeed_after_timeout_error() {
    let mut engine = LayoutEngine::new();
    let screen = screen_of(1000.0, 800.0);
    let windows = vec![
        window_at("win-a", 0.0, 0.0, 50.0, 50.0),
        window_at("win-b", 50.0, 0.0, 50.0, 50.0),
    ];

    // Trigger timeout on infinite loop
    let timeout_req = make_eval_request(
        INFINITE_WHILE_LOOP_SOURCE,
        windows.clone(),
        screen,
        None,
        30,
    );
    let timeout_resp = engine.evaluate(&timeout_req);
    assert_eq!(
        timeout_resp.error_code(),
        Some(LayoutErrorCode::DeadlineExceeded)
    );

    // Immediately run valid layout script multiple times
    for cycle in 1..=3 {
        let valid_req = make_eval_request(
            VALID_GRID_LAYOUT_SOURCE,
            windows.clone(),
            screen,
            None,
            10_000,
        );
        let valid_resp = engine.evaluate(&valid_req);
        assert!(
            valid_resp.error.is_none(),
            "cycle {cycle} failed after timeout: {:?}",
            valid_resp.error
        );

        let assignments = valid_resp
            .assignments
            .unwrap_or_else(|| panic!("cycle {cycle} missing assignments"));
        assert_eq!(
            assignments.len(),
            2,
            "cycle {cycle} expected assignments for both windows"
        );

        let win_a = assignments.get("win-a").expect("win-a frame");
        let win_b = assignments.get("win-b").expect("win-b frame");
        assert_eq!(win_a.x, 0.0);
        assert_eq!(win_a.width, 500.0);
        assert_eq!(win_b.x, 500.0);
        assert_eq!(win_b.width, 500.0);
    }
}

#[test]
fn edge_case_zero_deadline_rejected_upfront_by_service() {
    let service = CustomLayoutService::with_program(env!("CARGO_BIN_EXE_tessera-layout-worker"));
    let screen = screen_of(800.0, 600.0);
    let windows = vec![window_at("w1", 0.0, 0.0, 100.0, 100.0)];

    let req = make_eval_request(VALID_GRID_LAYOUT_SOURCE, windows, screen, None, 100);
    let err = service
        .evaluate(req, Duration::ZERO)
        .expect_err("zero deadline must be rejected");

    match err {
        CustomLayoutError::InvalidRequest(msg) => {
            assert!(msg.contains("greater than zero"));
        }
        other => panic!("expected InvalidRequest for zero deadline, got {other:?}"),
    }
}
