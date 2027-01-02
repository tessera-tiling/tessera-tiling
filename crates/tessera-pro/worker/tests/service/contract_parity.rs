// SPDX-License-Identifier: Elastic-2.0
//! Regression tests exercise the real sidecar, not a JavaScript surrogate.
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde_json::json;
use tessera_core::backoff::BASE_COOLDOWN;
use tessera_protocol::request::{Frame, JsWindow, LayoutChange, LayoutOperation, LayoutRequest};
use tessera_protocol::response::LayoutErrorCode;
use tessera_worker::{CustomLayoutService, placements};

use crate::request::DEADLINE;
use crate::service::service;

/// The deadline-miss test is about the miss, so its deadline is short.
const MISS_DEADLINE: Duration = Duration::from_millis(100);

#[test]
fn geometry_mutation_never_changes_initial_state_without_host_snapshot() {
    let service = service();
    let mut req = request(
        r#"function layout() { return {
        initialState: {count: 10},
        getFrameAssignments: function(windows, screen, state) {
            state.count++;
            return {'1': {x: screen.x, y: screen.y, width: state.count, height: 20}};
        }
    }; }"#,
    );
    req.state = None;
    for _ in 0..2 {
        let response = service.evaluate(req.clone(), DEADLINE).expect("geometry");
        assert_eq!(response.state, Some(json!({"count": 10})));
        assert_eq!(placements(&req, &response).unwrap()[0].frame.width(), 11);
    }
}

#[test]
fn script_loading_and_geometry_share_one_total_deadline() {
    let mut engine = tessera_worker::engine::LayoutEngine::new();
    let mut req = request(
        r#"
        var started = Date.now(); while (Date.now() - started < 120) {}
        function layout() { return {getFrameAssignments: function() {
            var started = Date.now(); while (Date.now() - started < 120) {}
            return {};
        }}; }
    "#,
    );
    req.timeout_ms = 200;
    assert_eq!(
        engine.evaluate(&req).error_code(),
        Some(LayoutErrorCode::DeadlineExceeded)
    );
}

#[test]
fn legacy_protocol_is_rejected_before_layout_execution() {
    let mut engine = tessera_worker::engine::LayoutEngine::new();
    let mut req = request("throw new Error('must not execute');");
    req.protocol_version = 1;
    let response = engine.evaluate(&req);
    assert_eq!(
        response.protocol_version,
        tessera_protocol::PROTOCOL_VERSION
    );
    assert_eq!(
        response.error_code(),
        Some(LayoutErrorCode::ProtocolVersion)
    );
}

#[test]
fn repeated_spawn_failures_are_rate_limited_without_automatic_retries() {
    let service = CustomLayoutService::with_program("/nonexistent-tessera-test-worker");
    let req = request("function layout() {return {};}");
    for _ in 0..3 {
        let error = service
            .evaluate(req.clone(), DEADLINE)
            .expect_err("spawn fails");
        assert!(
            matches!(error, tessera_worker::CustomLayoutError::WorkerFailed(ref detail) if detail.contains("could not start"))
        );
    }
    let error = service.evaluate(req, DEADLINE).expect_err("breaker open");
    assert!(
        matches!(error, tessera_worker::CustomLayoutError::WorkerFailed(ref detail) if detail.contains("circuit breaker"))
    );
}

#[test]
fn timeout_storm_opens_circuit_then_successful_probe_resets_it() {
    let base = Instant::now();
    let elapsed_ms = Arc::new(AtomicU64::new(0));
    let clock = Arc::clone(&elapsed_ms);
    let service =
        service().with_clock(move || base + Duration::from_millis(clock.load(Ordering::SeqCst)));
    let looping =
        request("function layout() {return {getFrameAssignments: function() {while(true) {}}};}");
    for _ in 0..3 {
        assert!(matches!(
            service.evaluate(looping.clone(), MISS_DEADLINE),
            Err(tessera_worker::CustomLayoutError::DeadlineExceeded { .. })
        ));
    }
    let valid =
        request("function layout() {return {getFrameAssignments: function() {return {};}};}");
    // A script this valid would return `Ok` if a worker had been spawned.
    let open = service.evaluate(valid.clone(), DEADLINE);
    assert!(
        matches!(&open, Err(tessera_worker::CustomLayoutError::WorkerFailed(detail)) if detail.contains("circuit breaker")),
        "{open:?}"
    );
    elapsed_ms.store(BASE_COOLDOWN.as_millis() as u64, Ordering::SeqCst);
    service
        .evaluate(valid, DEADLINE)
        .expect("successful half-open probe");
    assert!(matches!(
        service.evaluate(looping, MISS_DEADLINE),
        Err(tessera_worker::CustomLayoutError::DeadlineExceeded { .. })
    ));
    service
        .evaluate(request("function layout() {return {}; }"), DEADLINE)
        .expect("success reset failure streak");
}

#[test]
fn oversized_response_is_a_script_error_not_an_infrastructure_failure() {
    // The test classifies the error, it does not time the worker: building and encoding a 5 MB
    // string is CPU-bound, so a loaded host stretches it past DEADLINE (a miss reports
    // DeadlineExceeded and discards the worker).
    let deadline = Duration::from_secs(10);
    let service = service();
    let source = r#"function layout() { return {
        updateWithChange: function() { calls += 1; return {s: 'x'.repeat(5000000)}; },
        getFrameAssignments: function() {
            calls += 1;
            return {'1': {x: -100, y: -80, width: calls, height: 10}};
        }
    }; }
    var calls = 0;"#;
    let mut huge = request(source);
    huge.operation = LayoutOperation::Change {
        change: LayoutChange::Add {
            window_id: Some("1".into()),
        },
    };
    huge.state = None;
    for _ in 0..4 {
        let result = service.evaluate(huge.clone(), deadline);
        assert!(
            matches!(result, Err(tessera_worker::CustomLayoutError::Js { .. })),
            "{result:?}"
        );
    }
    // The counter spans the four rejected changes: same worker process, breaker closed.
    let response = service
        .evaluate(request(source), deadline)
        .expect("breaker stays closed");
    assert_eq!(response.assignments.expect("assignments")["1"].width, 5.0);
}

#[test]
fn state_depth_is_capped_so_the_client_can_parse_the_envelope() {
    let service = service();
    let source = r#"function layout() { return {
        updateWithChange: function(change) {
            calls += 1;
            let s = 0;
            for (let i = 0; i < Number(change.windowID); i++) s = {a: s};
            return s;
        },
        getFrameAssignments: function(windows) {
            calls += 1;
            return {'1': {x: -100, y: -80, width: calls, height: 10}};
        }
    }; }
    var calls = 0;"#;
    let nested = |depth: u32| {
        let mut req = request(source);
        req.operation = LayoutOperation::Change {
            change: LayoutChange::Add {
                window_id: Some(depth.to_string()),
            },
        };
        req
    };
    service
        .evaluate(nested(126), DEADLINE)
        .expect("depth 126 plus envelope fits client limit");
    for _ in 0..4 {
        assert!(matches!(
            service.evaluate(nested(127), DEADLINE),
            Err(tessera_worker::CustomLayoutError::Js { .. })
        ));
    }
    // The counter spans all five rejected or accepted changes: same worker process.
    let response = service
        .evaluate(request(source), DEADLINE)
        .expect("same worker still evaluates");
    assert_eq!(response.assignments.expect("assignments")["1"].width, 6.0);
}

fn request(source: &str) -> LayoutRequest {
    crate::request::request(
        source,
        vec![JsWindow::new(
            "1",
            Frame::new(-100.0, -80.0, 100.0, 80.0),
            true,
        )],
        Frame::new(-100.0, -80.0, 100.0, 80.0),
        Some(json!({"count": 0})),
    )
}

#[test]
fn change_uses_change_key() {
    let service = service();
    let mut req = request(
        r#"function layout() { return {
        updateWithChange: function(change, state) {
            return {count: state.count + (change.change === 'add' ? 1 : 0)};
        },
    }; }"#,
    );
    req.operation = LayoutOperation::Change {
        change: LayoutChange::Add {
            window_id: Some("1".into()),
        },
    };
    let response = service.evaluate(req, DEADLINE).expect("change");
    assert_eq!(response.state, Some(json!({"count": 1})));
}

#[test]
fn one_pixel_overflow_is_sanitized_in_wire_response_and_placements() {
    let service = service();
    let req = request(
        r#"function layout() { return {
        getFrameAssignments: function() {
            return {'1': {x: -101, y: -81, width: 102, height: 82, isMain: false}};
        }
    }; }"#,
    );
    let response = service
        .evaluate(req.clone(), DEADLINE)
        .expect("one pixel tolerance");
    let frame = response.assignments.as_ref().unwrap().get("1").unwrap();
    assert_eq!(
        (frame.x, frame.y, frame.width, frame.height),
        (-100.0, -80.0, 100.0, 80.0)
    );
    assert_eq!(frame.is_main, Some(false));
    assert_eq!(placements(&req, &response).unwrap()[0].frame.width(), 100);
}

#[test]
fn declared_extension_without_native_frames_is_not_silent_success() {
    let mut engine = tessera_worker::engine::LayoutEngine::new();
    let req = request(
        "function layout() { return {extends: 'tall', getFrameAssignments: function() { return {}; }}; }",
    );
    assert_eq!(
        engine.evaluate(&req).error_code(),
        Some(LayoutErrorCode::UnsupportedOperation)
    );
}

#[test]
fn describe_captures_extension_once_and_transports_native_frames() {
    let service = service();
    let mut req = request(
        r#"
        var captures = 0;
        function layout() {
            captures++;
            return { extends: 'tall', initialState: {captures: captures},
                getFrameAssignments: function(windows, screen, state, extended) {
                    if (captures !== 1 || !extended[0].isFocused) throw new Error('contract');
                    var result = {}; result[extended[0].id] = JSON.parse(JSON.stringify(extended[0].frame));
                    extended[0].frame.width = 3;
                    return JSON.parse(JSON.stringify(result));
                }
            };
        }
    "#,
    );
    req.operation = LayoutOperation::Describe;
    req.state = None;
    req.windows.clear();
    let description = service.evaluate(req.clone(), DEADLINE).expect("describe");
    assert_eq!(description.extends.as_deref(), Some("tall"));
    assert_eq!(description.state, Some(json!({"captures": 1})));
    assert!(description.assignments.is_none());
    req.operation = LayoutOperation::Evaluate;
    req.windows = request("").windows;
    req.extended_frames = Some(req.windows.clone());
    let response = service
        .evaluate(req.clone(), DEADLINE)
        .expect("extended frames");
    assert_eq!(response.extends.as_deref(), Some("tall"));
    assert_eq!(response.state, description.state);
    assert_eq!(placements(&req, &response).unwrap()[0].frame.width(), 100);
}

#[test]
fn extended_frames_reject_unknown_duplicate_and_invalid_geometry() {
    let mut engine = tessera_worker::engine::LayoutEngine::new();
    let mut req = request("function layout() { return {extends: 'tall'}; }");
    let window = req.windows[0].clone();
    let mut unknown = window.clone();
    unknown.id = "unknown".into();
    let mut invalid = window.clone();
    invalid.frame.width = f64::NAN;
    for frames in [vec![unknown], vec![window.clone(), window], vec![invalid]] {
        req.extended_frames = Some(frames);
        assert_eq!(
            engine.evaluate(&req).error_code(),
            Some(LayoutErrorCode::InvalidRequest)
        );
    }
}

#[test]
fn larger_overflow_and_empty_clipped_geometry_remain_invalid() {
    let mut engine = tessera_worker::engine::LayoutEngine::new();
    for frame in [
        "{x:-102,y:-80,width:100,height:80}",
        "{x:-100,y:-82,width:100,height:80}",
        "{x:-100,y:-80,width:102,height:80}",
        "{x:-100,y:-80,width:100,height:82}",
        "{x:0,y:-80,width:1,height:80}",
    ] {
        let source = format!(
            "function layout() {{return {{getFrameAssignments:function() {{return {{'1':{frame}}};}}}};}}"
        );
        assert_eq!(
            engine.evaluate(&request(&source)).error_code(),
            Some(LayoutErrorCode::InvalidGeometry)
        );
    }
}
