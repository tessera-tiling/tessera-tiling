// SPDX-License-Identifier: GPL-3.0-or-later
//! The guards of the live tests of `tessera-app`: the live-session guard of the backend support
//! crate, plus the two helpers only the app tests use.

pub use tessera_backend_test_support::live_session::{
    is_rerun, require_profile, skip, tool_listed, tool_required, under_test_env, unrun, unrun_line,
};

/// Runs this test binary again with `args`, its environment given as `envs` (set) and `removed`
/// (unset), and waits for it. A test that needs another process environment never changes its
/// own: when [`is_rerun`] is false it prepares what the child needs, calls this, asserts the
/// status and returns; the child runs the body. With `--exact` the child must report one passed test.
pub fn rerun_with_env(
    args: &[&str],
    envs: &[(&str, &std::ffi::OsStr)],
    removed: &[&str],
) -> std::process::ExitStatus {
    let mut child = std::process::Command::new(std::env::current_exe().expect("the test binary"));
    // `--include-ignored`: a quarantined (`#[ignore]`) parent must not filter its own child out.
    child
        .arg("--include-ignored")
        .args(args)
        .env("TESSERA_TEST_RERUN", "1");
    for (key, value) in envs {
        child.env(key, value);
    }
    for key in removed {
        child.env_remove(key);
    }
    let output = child.output().expect("the child run starts");
    {
        use std::io::Write;
        let _ = std::io::stdout().write_all(&output.stdout);
        let _ = std::io::stderr().write_all(&output.stderr);
    }
    // `--exact` with a renamed test filters nothing in and still exits 0: the child must have run one.
    if output.status.success() && args.contains(&"--exact") {
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            stdout.contains("1 passed"),
            "the child run matched no test: {args:?}"
        );
    }
    output.status
}

/// Refuses the user's own X display (`:0`) unless the test runs inside a VM session of the
/// live-session harness, whose own `:0` the test may use (`TESSERA_VM_SESSION`).
pub fn assert_not_user_display(display: &str) {
    assert!(
        display != ":0" || std::env::var_os("TESSERA_VM_SESSION").is_some(),
        "refusing to run against the user's display"
    );
}

/// A temporary config folder cannot isolate HKCU, a user service or a running
/// compositor. Require a disposable login, including its own desktop session.
pub fn require_disposable_login() {
    let identity = std::process::Command::new("whoami")
        .output()
        .expect("desktop identity");
    assert!(identity.status.success());
    let name = String::from_utf8(identity.stdout).expect("desktop login");
    assert_eq!(
        name.trim()
            .rsplit('\\')
            .next()
            .unwrap()
            .to_ascii_lowercase(),
        "tessera-smoke",
        "use a fresh tessera-smoke VM login with its own home and session"
    );
}
