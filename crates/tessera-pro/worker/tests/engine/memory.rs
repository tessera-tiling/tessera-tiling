// SPDX-License-Identifier: Elastic-2.0
//! Unit tests for memory limit enforcement and host process resilience in `tessera-worker`.
//!
//! Validates:
//! (1) allocation beyond the configured memory limit in a custom layout JS fails
//!     with an out-of-memory error;
//! (2) out-of-memory errors do not crash the host process.

use std::time::Duration;

use tessera_protocol::response::LayoutErrorCode;
use tessera_worker::engine::LayoutEngine;
use tessera_worker::{CustomLayoutError, CustomLayoutService};

use crate::builders::{screen_of, window_at};
use crate::request::make_eval_request;

// Contract tests, not timing tests: a tight deadline races OOM and reports DeadlineExceeded under CPU load.
const DEADLINE_MS: u64 = 10_000;

const VALID_COLUMN_LAYOUT: &str = r#"
function layout() {
    return {
        getFrameAssignments: function(windows, screen) {
            var out = {};
            var count = windows.length;
            if (count === 0) {
                return out;
            }
            var colWidth = screen.width / count;
            for (var i = 0; i < count; i++) {
                out[windows[i].id] = {
                    x: screen.x + (i * colWidth),
                    y: screen.y,
                    width: colWidth,
                    height: screen.height
                };
            }
            return out;
        }
    };
}
"#;

#[test]
fn allocation_beyond_memory_limit_fails_with_oom() {
    let mut engine = LayoutEngine::new();
    let screen = screen_of(1920.0, 1080.0);
    let windows = vec![window_at("win-1", 0.0, 0.0, 400.0, 300.0)];

    // Scenario A: Script top-level allocation exceeds heap limit during load
    let oom_source_load =
        "var huge = new Array(100000000).fill('heap'); function layout() { return {}; }";
    let request_load =
        make_eval_request(oom_source_load, windows.clone(), screen, None, DEADLINE_MS);
    let response_load = engine.evaluate(&request_load);

    assert!(
        response_load.assignments.is_none(),
        "assignments must be None on OOM"
    );
    let error_load = response_load
        .error
        .expect("must produce error on out of memory during script load");
    assert_eq!(
        error_load.code,
        LayoutErrorCode::JsException,
        "OOM during load must report JsException"
    );

    // Scenario B: Excessive heap allocation inside getFrameAssignments execution
    let oom_source_runtime = r#"
        var kept = [];
        function layout() {
            return {
                getFrameAssignments: function(windows, screen) {
                    while (true) {
                        kept.push(new Array(500000).fill(kept.length));
                    }
                    return {};
                }
            };
        }
    "#;
    let request_runtime = make_eval_request(
        oom_source_runtime,
        windows.clone(),
        screen,
        None,
        DEADLINE_MS,
    );
    let response_runtime = engine.evaluate(&request_runtime);

    assert!(
        response_runtime.assignments.is_none(),
        "assignments must be None on runtime OOM"
    );
    let error_runtime = response_runtime
        .error
        .expect("must produce error on out of memory during layout execution");
    assert_eq!(
        error_runtime.code,
        LayoutErrorCode::JsException,
        "OOM during execution must report JsException"
    );
}

#[test]
fn oom_does_not_crash_host_process() {
    let mut engine = LayoutEngine::new();
    let screen = screen_of(1920.0, 1080.0);
    let windows = vec![window_at("win-1", 0.0, 0.0, 100.0, 100.0)];

    let oom_script =
        "var huge = new Array(100000000).fill('oom'); function layout() { return {}; }";

    // Trigger OOM multiple times sequentially in-process
    for iteration in 0..5 {
        let req = make_eval_request(oom_script, windows.clone(), screen, None, DEADLINE_MS);
        let resp = engine.evaluate(&req);
        assert!(
            resp.error.is_some(),
            "iteration {iteration} must fail with structured error"
        );
        let err = resp.error.unwrap();
        assert_eq!(
            err.code,
            LayoutErrorCode::JsException,
            "iteration {iteration} must report JsException"
        );
    }

    // Host process survived without crash, panic, or abort.
    // The engine must discard the exhausted context and successfully evaluate valid scripts.
    let valid_req = make_eval_request(
        VALID_COLUMN_LAYOUT,
        windows.clone(),
        screen,
        None,
        DEADLINE_MS,
    );
    let valid_resp = engine.evaluate(&valid_req);
    assert!(
        valid_resp.error.is_none(),
        "engine must recover and evaluate valid layout after OOM: {:?}",
        valid_resp.error
    );
    let assignments = valid_resp
        .assignments
        .expect("must produce valid assignments after OOM recovery");
    assert!(
        assignments.contains_key("win-1"),
        "win-1 must have assignment after recovery"
    );

    // Also verify sidecar service client handles OOM without crashing host process
    let service = CustomLayoutService::with_program(env!("CARGO_BIN_EXE_tessera-layout-worker"));
    let service_req_oom = make_eval_request(oom_script, windows.clone(), screen, None, DEADLINE_MS);
    let service_res_oom = service.evaluate(service_req_oom, Duration::from_millis(DEADLINE_MS));
    match service_res_oom {
        Err(CustomLayoutError::Js { .. }) => {}
        other => panic!("expected CustomLayoutError::Js on OOM, got: {other:?}"),
    }

    // Sidecar service remains healthy and can evaluate valid layout
    let service_req_valid = make_eval_request(
        VALID_COLUMN_LAYOUT,
        windows.clone(),
        screen,
        None,
        DEADLINE_MS,
    );
    let service_res_valid = service.evaluate(service_req_valid, Duration::from_millis(DEADLINE_MS));
    assert!(
        service_res_valid.is_ok(),
        "sidecar service must evaluate valid layout after OOM: {:?}",
        service_res_valid.err()
    );
    let resp = service_res_valid.unwrap();
    assert!(
        resp.assignments.is_some(),
        "sidecar must return assignments"
    );
}
