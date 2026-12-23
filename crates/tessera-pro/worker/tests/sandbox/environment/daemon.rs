// SPDX-License-Identifier: Elastic-2.0
//! The sidecar must not inherit the daemon's environment.
//!
//! The sidecar evaluates untrusted JavaScript, so every variable the daemon
//! holds — session addresses, API tokens, credential helpers' paths — is a
//! secret it has no business seeing. The daemon therefore starts it with a
//! scrubbed environment (`worker_command`).
//!
//! The proof runs in a child process: the parent re-executes this test binary
//! with a canary variable in its environment, the child (the "daemon") spawns
//! the sidecar through the production command builder, and the child's own
//! `/proc/<pid>/environ` of the sidecar must not carry the canary. Reading
//! that file only proves something once the sidecar has exec'd, so the child
//! first completes a real evaluation over the pipe: the reply proves the
//! sidecar started, works with the scrubbed environment (its execution thread,
//! stdin and stdout), and is past `execve`.

#![cfg(all(target_os = "linux", feature = "sidecar"))]

use std::path::Path;
use std::process::{Child, Command, Stdio};

use serde_json::Value;
use tessera_protocol::frame::{read_sidecar_frame, write_sidecar_frame};
use tessera_worker::worker_command;

use crate::{FULL_SCREEN_LAYOUT, raw_evaluate_request};

/// Marks the re-executed child, the process that plays the daemon.
const DAEMON_ENV: &str = "TESSERA_TEST_DAEMON_ENV";
/// The secret the daemon holds and the sidecar must not see.
const CANARY_ENV: &str = "TESSERA_TEST_ENV_CANARY";
const CANARY_VALUE: &str = "canary-secret-value";

#[test]
fn the_sidecar_does_not_inherit_the_daemon_environment() {
    if std::env::var_os(DAEMON_ENV).is_some() {
        daemon_side();
        return;
    }

    // The daemon holds the canary in its own environment; the sidecar it
    // starts must not inherit it.
    let current_exe = std::env::current_exe().expect("current exe");
    let output = Command::new(current_exe)
        .arg("--nocapture")
        .arg("the_sidecar_does_not_inherit_the_daemon_environment")
        .env(DAEMON_ENV, "1")
        .env(CANARY_ENV, CANARY_VALUE)
        .env("LD_PRELOAD", "/nonexistent/tessera-test-preload.so")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run the daemon child");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "the daemon child failed (status={:?}):\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}",
        output.status.code()
    );
    assert!(
        stdout.contains("DAEMON_SAW_NO_CANARY"),
        "the daemon child did not reach its marker:\nSTDOUT:\n{stdout}\nSTDERR:\n{stderr}"
    );
}

/// The daemon side: hold the canary, start the sidecar through the production
/// command builder, and prove the sidecar neither sees the canary nor is
/// broken by the scrubbing.
fn daemon_side() {
    assert_eq!(
        std::env::var(CANARY_ENV).as_deref(),
        Ok(CANARY_VALUE),
        "the daemon child must hold the canary, or the check proves nothing"
    );

    let mut child = worker_command(
        Path::new(env!("CARGO_BIN_EXE_tessera-layout-worker")),
        std::env::var_os("PATH").as_deref(),
        None,
    )
    .spawn()
    .expect("start the sidecar");

    // A completed evaluation proves the sidecar exec'd (so its environment is
    // final) and that the scrubbed environment still lets it run a script on
    // its own thread, reading stdin and writing stdout.
    let response = evaluate(&mut child);
    assert!(
        response["error"].is_null(),
        "the sidecar must serve the request with a scrubbed environment: {response}"
    );
    assert_eq!(
        response["assignments"]["1"]["width"].as_f64(),
        Some(100.0),
        "the layout script must have run: {response}"
    );

    let environ = std::fs::read(format!("/proc/{}/environ", child.id()))
        .expect("read the sidecar's environment");
    let environ = String::from_utf8_lossy(&environ);
    assert!(
        !environ.contains(CANARY_ENV),
        "the sidecar inherited {CANARY_ENV}: {environ:?}"
    );
    assert!(
        !environ.contains("LD_PRELOAD"),
        "the sidecar inherited LD_PRELOAD: {environ:?}"
    );
    // The sidecar starts with an empty environment plus `PATH`, so nothing
    // else the daemon held can reach it.
    for entry in environ.split('\0').filter(|entry| !entry.is_empty()) {
        assert!(
            entry.starts_with("PATH="),
            "the sidecar inherited {entry:?} beyond PATH: {environ:?}"
        );
    }

    let _ = child.kill();
    let _ = child.wait();
    println!("DAEMON_SAW_NO_CANARY");
}

/// Sends one evaluation request to the sidecar and returns its reply.
fn evaluate(child: &mut Child) -> Value {
    let request = raw_evaluate_request(FULL_SCREEN_LAYOUT, 1000);
    let mut stdin = child.stdin.take().expect("sidecar stdin");
    write_sidecar_frame(
        &mut stdin,
        &serde_json::to_vec(&request).expect("serialize request"),
    )
    .expect("send request");
    let mut stdout = child.stdout.take().expect("sidecar stdout");
    let payload = read_sidecar_frame(&mut stdout)
        .expect("read response")
        .expect("the sidecar must answer before it exits");
    // Keep the pipes alive until the reply is in, then let the caller decide.
    child.stdin = Some(stdin);
    child.stdout = Some(stdout);
    serde_json::from_slice(&payload).expect("decode response")
}
