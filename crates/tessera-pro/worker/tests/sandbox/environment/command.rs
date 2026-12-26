// SPDX-License-Identifier: Elastic-2.0
//! `worker_command` hands the sidecar only `PATH`, on every Unix platform.
//!
//! Runs `env` through the production builder, so the check is not tied to
//! `/proc` and holds wherever the builder is compiled.

#![cfg(unix)]

use std::path::Path;
use std::process::Stdio;

use tessera_worker::worker_command;

#[test]
fn the_sidecar_command_inherits_only_path() {
    let path = std::env::var_os("PATH");
    let output = worker_command(Path::new("/usr/bin/env"), path.as_deref(), None)
        .stdin(Stdio::null())
        .output()
        .expect("run env through the worker command");
    assert!(output.status.success(), "env failed: {:?}", output.status);

    let stdout = String::from_utf8_lossy(&output.stdout);
    let inherited_path = path.is_some();
    for line in stdout.lines().filter(|line| !line.is_empty()) {
        assert!(
            line.starts_with("PATH="),
            "the sidecar command leaked {line:?}: {stdout:?}"
        );
    }
    assert_eq!(
        stdout.lines().any(|line| line.starts_with("PATH=")),
        inherited_path,
        "PATH must be forwarded exactly when the daemon has one: {stdout:?}"
    );
}

#[test]
fn the_log_file_travels_as_an_argument() {
    let output = worker_command(
        Path::new("/bin/echo"),
        None,
        Some(Path::new("/tmp/worker.log")),
    )
    .stdin(Stdio::null())
    .output()
    .expect("run echo through the worker command");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "--log-file /tmp/worker.log"
    );
}
