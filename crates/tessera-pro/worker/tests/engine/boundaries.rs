// SPDX-License-Identifier: Elastic-2.0
//! Exact boundaries of the engine's request and result limits.
//!
//! Each limit is tested on both sides: the largest accepted value passes and
//! the next one is refused with the typed error, so neither a stricter nor a
//! looser comparison goes unnoticed.

#![cfg(feature = "sidecar")]

use serde_json::Value;
use tessera_protocol::frame::SIDECAR_MAX_FRAME_BYTES as MAX_FRAME_BYTES;
use tessera_protocol::request::{
    Frame, JsWindow, LayoutOperation, LayoutRequest, MAX_WIRE_ENTRIES,
};
use tessera_protocol::response::{LayoutErrorCode, LayoutResponse};
use tessera_worker::MAX_SOURCE_BYTES;
use tessera_worker::engine::LayoutEngine;

fn request(source: &str, operation: LayoutOperation, windows: Vec<JsWindow>) -> LayoutRequest {
    LayoutRequest {
        operation,
        ..crate::request::request(source, windows, Frame::new(0.0, 0.0, 1920.0, 1080.0), None)
    }
}

fn windows(count: usize) -> Vec<JsWindow> {
    (1..=count)
        .map(|id| JsWindow::new(id.to_string(), Frame::new(0.0, 0.0, 10.0, 10.0), false))
        .collect()
}

fn problem(response: &LayoutResponse) -> (LayoutErrorCode, &str) {
    let problem = response
        .error
        .as_ref()
        .unwrap_or_else(|| panic!("expected an error, got {response:?}"));
    (problem.code, problem.message.as_str())
}

const EMPTY_LAYOUT: &str = "function layout() { return {}; }";

#[test]
fn a_source_of_exactly_the_maximum_size_is_accepted_and_one_byte_more_is_refused() {
    let padded = |size: usize| {
        let mut source = format!("{EMPTY_LAYOUT}\n//");
        source.push_str(&"x".repeat(size - source.len()));
        assert_eq!(source.len(), size);
        source
    };

    let mut engine = LayoutEngine::new();
    let exact = engine.evaluate(&request(
        &padded(MAX_SOURCE_BYTES),
        LayoutOperation::Describe,
        Vec::new(),
    ));
    assert_eq!(exact.error, None, "{exact:?}");

    let over = engine.evaluate(&request(
        &padded(MAX_SOURCE_BYTES + 1),
        LayoutOperation::Describe,
        Vec::new(),
    ));
    assert_eq!(
        problem(&over),
        (
            LayoutErrorCode::InvalidRequest,
            "source must be 1..=1048576 bytes"
        )
    );
}

#[test]
fn exactly_the_maximum_number_of_windows_is_accepted_and_one_more_is_refused() {
    const SOURCE: &str =
        "function layout() { return { getFrameAssignments: function () { return {}; } }; }";
    let mut engine = LayoutEngine::new();

    let exact = engine.evaluate(&request(
        SOURCE,
        LayoutOperation::Evaluate,
        windows(MAX_WIRE_ENTRIES),
    ));
    assert_eq!(exact.error, None, "{exact:?}");
    assert_eq!(exact.assignments, Some(Default::default()));

    let over = engine.evaluate(&request(
        SOURCE,
        LayoutOperation::Evaluate,
        windows(MAX_WIRE_ENTRIES + 1),
    ));
    assert_eq!(
        problem(&over),
        (
            LayoutErrorCode::InvalidRequest,
            "at most 4096 windows are supported"
        )
    );
}

#[test]
fn more_extended_frames_than_the_cap_are_refused_as_too_many_not_as_malformed() {
    let mut oversized = request(EMPTY_LAYOUT, LayoutOperation::Evaluate, windows(1));
    // Every frame is valid and names a known window; only their number is wrong.
    oversized.extended_frames = Some(vec![
        JsWindow::new(
            "1",
            Frame::new(0.0, 0.0, 10.0, 10.0),
            false
        );
        MAX_WIRE_ENTRIES + 1
    ]);
    let response = LayoutEngine::new().evaluate(&oversized);
    assert_eq!(
        problem(&response),
        (LayoutErrorCode::InvalidRequest, "too many extended frames")
    );
}

/// A layout whose `c` command returns a string of `length` JSON bytes: the
/// result is the string plus its two quotes.
fn command_returning_json_of(length: usize) -> (String, LayoutOperation) {
    let source = format!(
        "function layout() {{ return {{ commands: {{ c: {{ updateState: function () {{ \
         return 'x'.repeat({}); }} }} }} }}; }}",
        length - 2
    );
    let operation = LayoutOperation::Command {
        command: "c".to_owned(),
        focused_window: None,
    };
    (source, operation)
}

#[test]
fn a_result_of_exactly_the_frame_limit_is_accepted_and_one_byte_more_is_a_script_error() {
    let mut engine = LayoutEngine::new();

    let (source, operation) = command_returning_json_of(MAX_FRAME_BYTES);
    let exact = engine.evaluate(&request(&source, operation, Vec::new()));
    assert_eq!(
        exact.error, None,
        "no error expected for a result at the limit"
    );
    let Some(Value::String(text)) = &exact.state else {
        panic!(
            "the command state must be the returned string, got {:?}",
            exact.state
        );
    };
    assert_eq!(text.len(), MAX_FRAME_BYTES - 2);

    let (source, operation) = command_returning_json_of(MAX_FRAME_BYTES + 1);
    let over = engine.evaluate(&request(&source, operation, Vec::new()));
    assert_eq!(
        problem(&over),
        (
            LayoutErrorCode::JsException,
            "layout result of 4194305 bytes exceeds the 4194304 byte frame limit"
        )
    );
}

#[test]
fn a_layout_without_initial_state_describes_with_no_state() {
    let mut engine = LayoutEngine::new();
    let none = engine.evaluate(&request(
        EMPTY_LAYOUT,
        LayoutOperation::Describe,
        Vec::new(),
    ));
    assert_eq!(none.error, None);
    assert_eq!(none.state, None, "an absent initialState is no state");

    let null = engine.evaluate(&request(
        "function layout() { return { initialState: null }; }",
        LayoutOperation::Describe,
        Vec::new(),
    ));
    assert_eq!(null.error, None);
    assert_eq!(null.state, None, "a null initialState is no state");
}
