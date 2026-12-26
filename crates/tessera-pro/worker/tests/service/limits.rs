// SPDX-License-Identifier: Elastic-2.0
use std::io::{Read, Write};
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::builders::{screen_of, window_at};
use crate::request::make_eval_request;

fn run_worker(source: &str, timeout_ms: u64) -> (Value, bool) {
    let request = make_eval_request(
        source,
        vec![window_at("1", 0.0, 0.0, 10.0, 10.0)],
        screen_of(100.0, 100.0),
        None,
        timeout_ms,
    );
    let payload = serde_json::to_vec(&request).expect("serialize request");
    let mut child = Command::new(env!("CARGO_BIN_EXE_tessera-layout-worker"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start worker");
    let mut stdin = child.stdin.take().expect("worker stdin");
    stdin
        .write_all(
            &u32::try_from(payload.len())
                .expect("frame fits")
                .to_be_bytes(),
        )
        .expect("write frame header");
    stdin.write_all(&payload).expect("write request");
    drop(stdin);

    let mut stdout = Vec::new();
    child
        .stdout
        .take()
        .expect("worker stdout")
        .read_to_end(&mut stdout)
        .expect("read response");
    let status = child.wait().expect("wait for worker");
    assert!(stdout.len() >= 4, "worker must return a framed response");
    let length = u32::from_be_bytes(stdout[..4].try_into().expect("four-byte header")) as usize;
    assert_eq!(stdout.len(), length + 4, "response frame length");
    (
        serde_json::from_slice(&stdout[4..]).expect("decode response"),
        status.success(),
    )
}

#[test]
fn runtime_deadline_interrupts_infinite_layout_and_worker_exits() {
    let (response, success) = run_worker("function layout() { while (true) {} }", 25);
    assert_eq!(response["error"]["code"], "deadline_exceeded");
    assert!(success, "worker exits cleanly after reporting a deadline");
}

#[test]
fn runtime_rejects_excessive_heap_and_stack_use() {
    for source in [
        "var huge = new Array(100000000).fill('heap'); function layout() { return {}; }",
        "function recurse() { return recurse(); } recurse(); function layout() { return {}; }",
    ] {
        let (response, success) = run_worker(source, 2_000);
        assert!(success, "resource failure is reported as a response");
        assert_eq!(response["error"]["code"], "js_exception", "{source}");
    }
}

/// Recursion that crosses native frames (`map` callbacks) eats the most C stack
/// per JS call; it must still end in a `RangeError` reported as a response, not
/// in a crashed worker.
#[test]
fn deep_native_recursion_is_a_range_error_not_a_crash() {
    for body in [
        "function recurse() { return [0].map(recurse); } recurse();",
        "function recurse() { return recurse() + 1; } recurse();",
        "function recurse() { return JSON.stringify({ toJSON: recurse }); } recurse();",
    ] {
        let (response, success) = run_worker(
            &format!("{body} function layout() {{ return {{}}; }}"),
            5_000,
        );
        assert!(success, "{body}: the worker must survive the overflow");
        assert_eq!(
            response["error"]["code"], "js_exception",
            "{body}: {response}"
        );
        assert!(
            response["error"]["message"]
                .as_str()
                .is_some_and(|message| message.contains("stack")),
            "{body}: {response}"
        );
    }
}

#[test]
fn runtime_exposes_no_host_io_or_module_apis() {
    let (response, success) = run_worker(
        "if (typeof require !== 'undefined' || typeof process !== 'undefined' || typeof fetch !== 'undefined' || typeof std !== 'undefined' || typeof os !== 'undefined' || typeof scriptArgs !== 'undefined') throw new Error('host API exposed'); function layout() { return {}; }",
        2_000,
    );
    assert!(success);
    assert!(response["error"].is_null(), "unexpected error: {response}");
}

/// A result string larger than one response frame is refused before it is
/// parsed: before the guard it was parsed whole (and then rejected for its
/// unknown key), amplifying the 5 MiB string into a much larger `Value`.
#[test]
fn a_result_larger_than_a_frame_is_refused_before_parsing() {
    let oversized = "function layout() { return { getFrameAssignments: function () { \
        return { '1': { x: 0, y: 0, width: 10, height: 10 }, pad: 'x'.repeat(5 * 1024 * 1024) }; } }; }";
    let (response, success) = run_worker(oversized, 5_000);
    assert!(success, "the oversized result is reported as a response");
    assert_eq!(response["error"]["code"], "js_exception", "{response}");
    assert!(
        response["error"]["message"]
            .as_str()
            .is_some_and(|message| message.contains("exceeds")),
        "{response}"
    );

    let normal = "function layout() { return { getFrameAssignments: function () { \
        return { '1': { x: 0, y: 0, width: 10, height: 10 } }; } }; }";
    let (response, success) = run_worker(normal, 5_000);
    assert!(success);
    assert!(response["error"].is_null(), "{response}");
}

#[test]
fn a_script_that_exhausts_the_heap_gets_a_fresh_context() {
    use tessera_protocol::request::{Frame, JsWindow};
    use tessera_worker::engine::LayoutEngine;

    // Every evaluation keeps ~4 MiB more in a module global, so the 32 MiB
    // heap fills after a handful of calls.
    let source = "var kept = []; function layout() { return { getFrameAssignments: function (windows) { kept.push(new Array(500000).fill(kept.length)); var out = {}; out[windows[0].id] = { x: 0, y: 0, width: 10, height: 10 }; return out; } }; }";
    let request = crate::request::make_eval_request(
        source,
        vec![JsWindow::new("1", Frame::new(0.0, 0.0, 10.0, 10.0), false)],
        Frame::new(0.0, 0.0, 100.0, 100.0),
        None,
        2_000,
    );
    let mut engine = LayoutEngine::new();
    let exhausted = (0..64)
        .map(|_| engine.evaluate(&request))
        .find_map(|response| response.error)
        .expect("the leaking script must exhaust the heap");
    assert_eq!(
        exhausted.code,
        tessera_protocol::response::LayoutErrorCode::JsException,
        "{exhausted:?}"
    );

    // The exhausted context is never reused: the script loads again with an
    // empty heap and evaluates.
    let response = engine.evaluate(&request);
    assert!(
        response.error.is_none(),
        "the heap stayed full after the failure: {:?}",
        response.error
    );
}
