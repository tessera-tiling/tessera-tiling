// SPDX-License-Identifier: Elastic-2.0
//! Deterministic tests for QuickJS error recovery and protocol validation.
//!
//! All tests drive [`LayoutEngine`] directly — no sidecar process — so they
//! are fast and reproducible. The key invariant under test: a failure in one
//! evaluation (syntax error, thrown exception, bad return value, protocol
//! violation) does **not** prevent a subsequent valid evaluation from
//! succeeding.

#![cfg(feature = "sidecar")]

use tessera_protocol::request::{Frame, LayoutRequest};
use tessera_protocol::response::LayoutErrorCode;
use tessera_worker::engine::LayoutEngine;

use crate::builders::window_100x100;
use crate::request::make_eval_request;

fn screen() -> Frame {
    Frame::new(0.0, 0.0, 1920.0, 1080.0)
}

fn req(source: &str) -> LayoutRequest {
    make_eval_request(source, vec![window_100x100("1")], screen(), None, 2_000)
}

/// A minimal valid layout: returns one frame per window.
const VALID: &str = r#"
function layout() {
  return {
    getFrameAssignments: function (windows) {
      var out = {};
      out[windows[0].id] = { x: 0, y: 0, width: 100, height: 100 };
      return out;
    }
  };
}
"#;

#[test]
fn zero_timeout_ms_produces_invalid_request_error() {
    let mut engine = LayoutEngine::new();
    let mut request = req(VALID);
    request.timeout_ms = 0;
    let response = engine.evaluate(&request);
    assert_eq!(
        response.error.as_ref().map(|e| e.code),
        Some(LayoutErrorCode::InvalidRequest),
        "unexpected response: {response:?}",
    );
}

#[test]
fn empty_source_produces_invalid_request_error() {
    let mut engine = LayoutEngine::new();
    let mut request = req(VALID);
    request.source = String::new();
    let response = engine.evaluate(&request);
    assert_eq!(
        response.error.as_ref().map(|e| e.code),
        Some(LayoutErrorCode::InvalidRequest),
        "unexpected response: {response:?}",
    );
}

#[test]
fn syntax_error_produces_js_exception_then_valid_eval_succeeds() {
    let mut engine = LayoutEngine::new();

    // Broken source: unclosed parameter list.
    let broken = "function layout( { return {}; }";
    let bad = engine.evaluate(&req(broken));
    assert_eq!(
        bad.error.as_ref().map(|e| e.code),
        Some(LayoutErrorCode::JsException),
        "syntax error should produce JsException: {bad:?}",
    );

    // Now a valid source with a *different* source string forces a fresh load.
    let good = engine.evaluate(&req(VALID));
    assert!(
        good.error.is_none(),
        "valid eval after syntax error should succeed: {good:?}",
    );
}

#[test]
fn thrown_exception_in_layout_body_produces_js_exception_then_valid_eval_succeeds() {
    let mut engine = LayoutEngine::new();

    let throwing = r#"
function layout() {
  throw new Error("deliberate test failure");
}
"#;
    let bad = engine.evaluate(&req(throwing));
    assert_eq!(
        bad.error.as_ref().map(|e| e.code),
        Some(LayoutErrorCode::JsException),
        "thrown exception should produce JsException: {bad:?}",
    );

    // Different valid source: engine must load fresh and succeed.
    let good = engine.evaluate(&req(VALID));
    assert!(
        good.error.is_none(),
        "valid eval after thrown exception should succeed: {good:?}",
    );
}

#[test]
fn missing_layout_function_produces_js_exception_then_valid_eval_succeeds() {
    let mut engine = LayoutEngine::new();

    // Source does not define `layout` — capture fails.
    let no_fn = "var x = 42;";
    let bad = engine.evaluate(&req(no_fn));
    assert_eq!(
        bad.error.as_ref().map(|e| e.code),
        Some(LayoutErrorCode::JsException),
        "missing layout() should produce JsException: {bad:?}",
    );

    let good = engine.evaluate(&req(VALID));
    assert!(
        good.error.is_none(),
        "valid eval after missing layout() should succeed: {good:?}",
    );
}

#[test]
fn layout_returning_null_is_refused_with_a_typed_js_exception() {
    // The prelude's capture step requires an object, so `null` throws there;
    // the engine must surface a typed error and keep serving evaluations.
    let mut engine = LayoutEngine::new();

    let null_return = "function layout() { return null; }";
    let bad = engine.evaluate(&req(null_return));
    assert_eq!(
        bad.error.as_ref().map(|e| e.code),
        Some(LayoutErrorCode::JsException),
        "layout() returning null should produce JsException: {bad:?}",
    );

    let good = engine.evaluate(&req(VALID));
    assert!(
        good.error.is_none(),
        "valid eval after null-return layout should succeed: {good:?}",
    );
}
