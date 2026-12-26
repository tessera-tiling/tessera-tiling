// SPDX-License-Identifier: Elastic-2.0
//! Two recovery contracts of the real sidecar and its client:
//! the sidecar exits on its own after reporting a deadline miss, and a script
//! rejection resets the count of consecutive infrastructure failures.

#![cfg(all(feature = "sidecar", unix))]

use std::process::{Command, Stdio};
use std::time::Duration;

use tessera_protocol::frame::{read_sidecar_frame, write_sidecar_frame};
use tessera_protocol::request::LayoutRequest;
use tessera_protocol::response::{LayoutErrorCode, LayoutResponse};
use tessera_worker::CustomLayoutError;

use crate::builders::{screen_of, window_at};
use crate::service::service;

const LOOPS_FOREVER: &str = "function layout() { return { getFrameAssignments: \
     function () { while (true) {} } }; }";
const THROWS: &str = "function layout() { return { getFrameAssignments: \
     function () { throw new Error('rejected by the script'); } }; }";
const FINE: &str = "function layout() { return { getFrameAssignments: \
     function () { return {}; } }; }";

fn request(source: &str, timeout_ms: u64) -> LayoutRequest {
    crate::request::make_eval_request(
        source,
        vec![window_at("1", 0.0, 0.0, 10.0, 10.0)],
        screen_of(100.0, 100.0),
        None,
        timeout_ms,
    )
}

#[test]
fn the_sidecar_exits_by_itself_after_reporting_a_deadline_miss() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tessera-layout-worker"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start the worker");
    // Held open until the exit is observed: EOF must not be what ends the worker.
    let mut stdin = child.stdin.take().expect("worker stdin");
    let mut stdout = child.stdout.take().expect("worker stdout");

    let payload = serde_json::to_vec(&request(LOOPS_FOREVER, 100)).expect("serialize");
    write_sidecar_frame(&mut stdin, &payload).expect("send the request");
    let reply = read_sidecar_frame(&mut stdout)
        .expect("read the reply")
        .expect("a reply before the worker exits");
    let response: LayoutResponse = serde_json::from_slice(&reply).expect("decode the reply");
    let code = response.error.as_ref().map(|problem| problem.code);
    assert_eq!(
        code,
        Some(LayoutErrorCode::DeadlineExceeded),
        "{response:?}"
    );

    let pid = child.id();
    let (exited, status) = std::sync::mpsc::channel();
    let waiter =
        std::thread::spawn(move || exited.send(child.wait().expect("wait for the worker")));
    let Ok(status) = status.recv_timeout(Duration::from_secs(10)) else {
        let _ = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
        let _ = waiter.join();
        panic!("the worker kept running after it reported a deadline miss");
    };
    waiter.join().expect("the wait thread").ok();
    assert!(status.success(), "{status:?}");
    drop(stdin);
}

#[test]
fn a_script_error_clears_the_run_of_infrastructure_failures_before_the_circuit_opens() {
    let service = service();
    let deadline = Duration::from_millis(300);

    // Two deadline misses: two consecutive infrastructure failures.
    for _ in 0..2 {
        let result = service.evaluate(request(LOOPS_FOREVER, 1), deadline);
        assert!(
            matches!(result, Err(CustomLayoutError::DeadlineExceeded { .. })),
            "{result:?}"
        );
    }
    // A script that throws is not an infrastructure failure: it ends the run.
    let rejected = service.evaluate(request(THROWS, 1), Duration::from_secs(10));
    assert!(
        matches!(&rejected, Err(CustomLayoutError::Js { message }) if message.contains("rejected by the script")),
        "{rejected:?}"
    );
    // One more miss: the third failure overall, but only the first of a new run.
    let third = service.evaluate(request(LOOPS_FOREVER, 1), deadline);
    assert!(
        matches!(third, Err(CustomLayoutError::DeadlineExceeded { .. })),
        "{third:?}"
    );

    // The circuit is still closed: the next call spawns a worker at once.
    let next = service.evaluate(request(FINE, 1), Duration::from_secs(10));
    assert!(next.is_ok(), "the circuit must not be open yet: {next:?}");
}

#[test]
fn an_isolated_client_answers_while_the_circuit_of_the_first_one_is_open() {
    // The clock stands still, so the open circuit never admits a call.
    let now = std::time::Instant::now();
    let service = service().with_clock(move || now);
    for _ in 0..3 {
        let missed = service.evaluate(request(LOOPS_FOREVER, 1), Duration::from_millis(300));
        assert!(
            matches!(missed, Err(CustomLayoutError::DeadlineExceeded { .. })),
            "{missed:?}"
        );
    }

    let refused = service.evaluate(request(FINE, 1), Duration::from_secs(10));
    assert!(
        matches!(refused, Err(CustomLayoutError::WorkerFailed(_))),
        "{refused:?}"
    );
    let answered = service
        .isolated()
        .evaluate(request(FINE, 1), Duration::from_secs(10));
    assert!(answered.is_ok(), "{answered:?}");
}
