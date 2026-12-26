// SPDX-License-Identifier: GPL-3.0-or-later
//! The harness the tests that need a fresh process share. The test binary runs
//! itself again, with one test selected and the environment that marks the
//! child.
//!
//! The unit tests of the library reach this file with `#[path]`, like the test
//! binaries of the crate do.

use std::ffi::OsStr;

/// Runs this test binary again, with `test_name` as the only test it runs, and
/// with `envs` in its environment. Returns what the child wrote to standard
/// output.
///
/// The child knows that it is the child by the environment the caller sets, and
/// takes the branch the parent left to it.
///
/// # Panics
///
/// The child did not start, it failed, or it did not run `test_name`. The panic
/// carries what it wrote.
#[allow(dead_code)] // Some binaries inspect the exit status before the assertions.
pub fn run_in_child(test_name: &str, envs: &[(&str, &OsStr)]) -> String {
    run_in_child_checked(test_name, envs, |_| {})
}

/// Inspect the completed run before enforcing the single-test success checks.
pub fn run_in_child_checked(
    test_name: &str,
    envs: &[(&str, &OsStr)],
    inspect: impl FnOnce(&std::process::Output),
) -> String {
    let output =
        std::process::Command::new(std::env::current_exe().expect("the test binary has a path"))
            .args([
                "--exact",
                test_name,
                "--include-ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .envs(envs.iter().copied())
            .output()
            .expect("the child process starts");
    inspect(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "the child run of {test_name} failed:\n{stdout}\n{stderr}"
    );
    assert!(
        stdout.contains("test result: ok. 1 passed; 0 failed;"),
        "the child did not run {test_name}:\n{stdout}\n{stderr}"
    );
    stdout.into_owned()
}
