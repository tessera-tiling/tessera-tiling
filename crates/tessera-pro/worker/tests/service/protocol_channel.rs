// SPDX-License-Identifier: Elastic-2.0
use std::io::Write;
use std::process::{Command, Stdio};

/// The framed protocol owns stdout: a failing worker must report on stderr and
/// leave stdout empty, so a parent reading frames never sees a diagnostic.
#[test]
fn a_failing_worker_reports_on_stderr_and_keeps_stdout_clean() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tessera-layout-worker"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start worker");
    child
        .stdin
        .take()
        .expect("worker stdin")
        .write_all(&[0_u8, 0])
        .expect("write a truncated frame header");

    let output = child.wait_with_output().expect("wait for worker");
    assert!(
        !output.status.success(),
        "a framing error must fail the worker"
    );
    assert!(
        output.stdout.is_empty(),
        "stdout carries the protocol, not diagnostics: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("framing error"), "{stderr}");
}

#[test]
fn malformed_request_reports_the_json_line_and_column() {
    let payload = b"{\n  \"protocol_version\":\n}";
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
                .expect("frame length fits")
                .to_be_bytes(),
        )
        .expect("write frame header");
    stdin.write_all(payload).expect("write malformed request");
    drop(stdin);

    let output = child.wait_with_output().expect("wait for worker");
    assert!(output.status.success());
    let length =
        u32::from_be_bytes(output.stdout[..4].try_into().expect("response header")) as usize;
    assert_eq!(output.stdout.len(), length + 4);
    let response: serde_json::Value =
        serde_json::from_slice(&output.stdout[4..]).expect("worker response JSON");
    let message = response["error"]["message"]
        .as_str()
        .expect("malformed request has an error message");
    assert!(message.contains("line 3 column 1"), "{message}");
}
