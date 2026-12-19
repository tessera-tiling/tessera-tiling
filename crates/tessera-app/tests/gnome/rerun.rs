// SPDX-License-Identifier: GPL-3.0-or-later
//! The parent half of a test that needs another process environment: a fake GNOME extension
//! socket in a private `XDG_RUNTIME_DIR`, the shipped extension installed in a private data home,
//! and the test run again as a child with that environment (see `test_env::rerun_with_env`).

use std::ffi::OsStr;

use crate::shell_control::install_files;

use super::fake_shell::Dir;
use super::test_env;

/// Runs `test` again in a child whose runtime dir is `runtime_name`'s fake-shell directory;
/// `extra` is set and `removed` unset on top. Asserts the exact test ran and passed.
/// `test` is the full name of the test (`module::name`): `--exact` matches the whole name.
pub fn rerun_in_gnome_session(
    test: &str,
    runtime_name: &str,
    extra: &[(&str, &OsStr)],
    removed: &[&str],
) {
    let runtime = Dir::new(runtime_name);
    let data = tempfile::tempdir().unwrap();
    // The installed copy is the shipped one (every file of it), so the integrity check passes.
    install_files(data.path()).unwrap();
    let socket = runtime.socket();
    let mut envs = vec![
        ("XDG_RUNTIME_DIR", socket.parent().unwrap().as_os_str()),
        ("XDG_DATA_HOME", data.path().as_os_str()),
    ];
    envs.extend_from_slice(extra);
    let args = [test, "--exact", "--nocapture", "--test-threads=1"];
    let status = test_env::rerun_with_env(&args, &envs, removed);
    assert!(status.success(), "the child run failed: {status}");
}
