// SPDX-License-Identifier: GPL-3.0-or-later
//! The re-run of a test binary under another process environment. Safe code only:
//! `tessera-ui-qt` forbids `unsafe`.

/// Names the environment variable that marks the child run of [`rerun_with_env`].
const RERUN_MARKER: &str = "TESSERA_TEST_RERUN";

/// `true` in the child process [`rerun_with_env`] started: the test body runs for real there.
pub fn is_rerun() -> bool {
    std::env::var_os(RERUN_MARKER).is_some()
}

/// Runs this test binary again with `args`, its environment given as `envs` (set) and `removed`
/// (unset), and waits for it. A test that needs another process environment never changes its
/// own: when [`is_rerun`] is false it prepares what the child needs, calls this, asserts the
/// status and returns; the child runs the body.
pub fn rerun_with_env(
    args: &[&str],
    envs: &[(&str, &std::ffi::OsStr)],
    removed: &[&str],
) -> std::process::ExitStatus {
    let mut child = std::process::Command::new(std::env::current_exe().expect("the test binary"));
    child.args(args).env(RERUN_MARKER, "1");
    for (key, value) in envs {
        child.env(key, value);
    }
    for key in removed {
        child.env_remove(key);
    }
    child.status().expect("the child run starts")
}
