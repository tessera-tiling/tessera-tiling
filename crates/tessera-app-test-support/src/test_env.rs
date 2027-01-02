// SPDX-License-Identifier: GPL-3.0-or-later
//! The guards of the live tests of `tessera-app`: the live-session guard of the backend support
//! crate, plus the helpers only the app tests use.

pub use tessera_backend_test_support::live_session::{
    require_profile, skip, tool_listed, tool_required, under_test_env, unrun, unrun_line,
};

/// Whether this is the child [`rerun_with_env`] started. The child uses the folders its parent
/// gave it; in any other test program `platform::dirs()` is an error. Only that function is
/// locked: `platform::runtime_dir()`, a path built another way and a command started without
/// [`own_home`] still reach the session.
pub fn is_rerun() -> bool {
    let child = tessera_backend_test_support::live_session::is_rerun();
    if child {
        tessera_app::platform::use_session_folders();
    }
    child
}

/// Prepares this test for the live session it runs in: it uses the folders of that session, and
/// on GNOME Shell, whose extension serves only listed executables, this test binary is listed.
pub fn admit_live_peer() {
    tessera_app::platform::use_session_folders();
    #[cfg(target_os = "linux")]
    if tessera_backend_gnome::doubles::gnome_live::shell_answers() {
        tessera_backend_gnome::doubles::gnome_live::admit_once();
    }
}

/// Gives `command` its own folders below `home`: whatever it runs resolves no folder of the person.
/// Values set on `command` afterwards replace these.
pub fn own_home(command: &mut std::process::Command, home: &std::path::Path) {
    for (key, folder) in [
        ("HOME", ""),
        ("XDG_CONFIG_HOME", ".config"),
        ("XDG_DATA_HOME", ".local/share"),
        ("XDG_STATE_HOME", ".local/state"),
        ("XDG_CACHE_HOME", ".cache"),
        ("XDG_RUNTIME_DIR", "run"),
        ("USERPROFILE", ""),
        ("APPDATA", "AppData/Roaming"),
        ("LOCALAPPDATA", "AppData/Local"),
    ] {
        let folder = home.join(folder);
        std::fs::create_dir_all(&folder).expect("a folder of the child");
        command.env(key, folder);
    }
}

/// Runs this test binary again with `args`, its environment given as `envs` (set) and `removed`
/// (unset), and waits for it. The child has a home of its own ([`own_home`]), which `envs` can
/// replace. A test that needs another process environment never changes its own: when [`is_rerun`] is false it prepares what the child needs, calls this, asserts the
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
    let home = tempfile::tempdir().expect("a home for the child");
    own_home(&mut child, home.path());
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
