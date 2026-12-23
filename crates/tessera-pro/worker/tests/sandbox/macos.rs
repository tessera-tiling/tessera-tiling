// SPDX-License-Identifier: Elastic-2.0
//! The macOS Seatbelt sandbox of the layout worker, proved against the real binary and
//! a real confined process.
//!
//! `worker_binary_evaluates_scripts_inside_its_sandbox` runs the sidecar with its
//! Seatbelt deny-all profile and shows a script still runs on the inherited pipes. The
//! probe test re-executes this test binary, confines it with `hardening::apply` and checks
//! from inside what the profile denies.

#![cfg(all(target_os = "macos", feature = "sidecar"))]

use std::fs::File;
use std::io::Read;
use std::net::TcpListener;
use std::process::{Command, Stdio};

use serde_json::Value;
use tessera_protocol::frame::{read_sidecar_frame, write_sidecar_frame};
use tessera_worker::hardening;

use crate::{FULL_SCREEN_LAYOUT, raw_evaluate_request};

const CHILD_ENV: &str = "TESSERA_TEST_MACOS_SANDBOX_CHILD";
/// Printed by the child once every denial was observed.
const CHILD_PROBE_OK: &str = "MACOS_SANDBOX_PROBE_OK";

#[test]
fn worker_binary_evaluates_scripts_inside_its_sandbox() {
    let request = raw_evaluate_request(FULL_SCREEN_LAYOUT, 1000);
    let mut child = Command::new(env!("CARGO_BIN_EXE_tessera-layout-worker"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start worker");
    let mut stdin = child.stdin.take().expect("worker stdin");
    write_sidecar_frame(
        &mut stdin,
        &serde_json::to_vec(&request).expect("serialize"),
    )
    .expect("send");
    let mut stdout = child.stdout.take().expect("worker stdout");
    let payload = read_sidecar_frame(&mut stdout)
        .expect("read response")
        .expect("the worker must answer before it exits");
    drop(stdin);
    let status = child.wait().expect("wait for worker");
    let mut stderr = String::new();
    child
        .stderr
        .take()
        .expect("worker stderr")
        .read_to_string(&mut stderr)
        .expect("read stderr");
    let response: Value = serde_json::from_slice(&payload).expect("decode response");
    assert!(
        response["error"].is_null(),
        "the sandboxed worker must serve this request: {response}\nstderr: {stderr}"
    );
    assert_eq!(
        response["assignments"]["1"]["width"].as_f64(),
        Some(100.0),
        "{response}"
    );
    assert!(status.success(), "{status:?}");
}

/// Runs in the confined child: every denial below is observed, not assumed.
fn probe_denials() {
    let held = File::open("/etc/hosts").expect("baseline: /etc/hosts opens before the sandbox");
    hardening::apply().expect("sandbox_init enters the deny-all profile");
    assert!(
        File::open("/etc/hosts").is_err(),
        "file open must be denied"
    );
    assert!(
        TcpListener::bind("127.0.0.1:0").is_err(),
        "network bind must be denied"
    );
    assert!(
        Command::new("/usr/bin/true").spawn().is_err(),
        "exec must be denied"
    );
    let mut text = String::new();
    // A descriptor opened before the sandbox keeps working: the pipes the daemon passes do too.
    let mut held = held;
    held.read_to_string(&mut text)
        .expect("the held descriptor still reads");
    assert!(!text.is_empty());
}

#[test]
fn a_confined_process_cannot_open_files_bind_sockets_or_exec() {
    if std::env::var_os(CHILD_ENV).is_some() {
        probe_denials();
        println!("{CHILD_PROBE_OK}");
        return;
    }
    // A name filter that matches no test makes the child exit 0 without
    // running the probe, so the parent also requires the child's marker.
    let output = Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "a_confined_process_cannot_open_files_bind_sockets_or_exec",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, "1")
        .output()
        .expect("run the confined child");
    assert!(
        output.status.success(),
        "the confined probe failed:\nSTDOUT:\n{}\nSTDERR:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains(CHILD_PROBE_OK),
        "the confined child never ran the probe:\n{}",
        String::from_utf8_lossy(&output.stdout)
    );
}
