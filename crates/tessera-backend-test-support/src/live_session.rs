// SPDX-License-Identifier: GPL-3.0-or-later
//! Guards of the Tier 4 live tests (`#[ignore]`d, run with `--ignored` under the live-session harness).
//!
//! A live test names the harness profiles it accepts. A run without any harness (`TESSERA_TEST_ENV`
//! unset) or without a tool the test needs never passes: the guard prints the `UNRUN` line the gate
//! collects and exits with code 3, the exit code of every route that did not run. A harness of
//! another profile is the profile matrix working as designed: the line is printed and the caller
//! returns, because that test belongs to another profile's run.
#![allow(clippy::disallowed_methods)] // Test-only guards read the harness variables.

use std::io::Write;

/// The exit code of a run that could not start for a missing precondition.
pub const EXIT_UNRUN: i32 = 3;
thread_local! {
    static SKIP_REASON: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    static FAILURE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// Records that the current native case did not run, without changing its console output.
pub fn mark_unrun(reason: &str) {
    SKIP_REASON.with_borrow_mut(|value| *value = Some(reason.to_owned()));
}

pub(crate) fn take_unrun() -> Option<String> {
    SKIP_REASON.with_borrow_mut(Option::take)
}

/// Records the name of a failed inner case for its enclosing native case.
pub fn mark_failure(name: &str) {
    FAILURE.with_borrow_mut(|value| *value = Some(name.to_owned()));
}

pub(crate) fn take_failure() -> Option<String> {
    FAILURE.with_borrow_mut(Option::take)
}

/// The line to print when a live test must not run, or `None` when `env` (the value of
/// `TESSERA_TEST_ENV`, `<profile>:<pid>`) names one of the `profiles` the test accepts.
#[must_use]
pub fn unrun_line(test: &str, profiles: &[&str], env: Option<&str>) -> Option<String> {
    // The harness exports `<profile>:<pid>`; compare the whole profile name, never a prefix.
    if env.is_some_and(|env| profiles.contains(&env.split(':').next().unwrap_or_default())) {
        return None;
    }
    let seen = env.map_or_else(
        || "TESSERA_TEST_ENV unset".to_owned(),
        |env| format!("TESSERA_TEST_ENV={env}"),
    );
    Some(format!(
        "UNRUN: {test} needs the live-session harness {} ({seen})",
        profiles.join("|")
    ))
}

/// The line [`skip`] prints.
#[must_use]
pub fn skip_line(test: &str, reason: &str) -> String {
    format!("UNRUN: {test}: {reason}")
}

/// Prints `UNRUN <test>: <reason>` through `io::stderr()`: libtest captures only the print macros,
/// so this line stays visible for a passing test without `--nocapture`.
pub fn skip(test: &str, reason: &str) {
    mark_unrun(reason);
    let _ = writeln!(std::io::stderr(), "{}", skip_line(test, reason));
}

/// `true` when the Shell of the profile may be killed: only a throwaway container's, whose PID
/// namespace and runtime directories are its own. A container marker file alone is not enough
/// (a copied marker or a shared namespace would pass), so PID 1 must also be the container's
/// entrypoint, never the init of a real session (the GNOME VM), and the Shell the profile
/// runs must be this user's. A test that replaces the Shell would leave a real session dead
/// for every test after it.
pub fn throwaway_shell(test: &str) -> bool {
    let marker = ["/.dockerenv", "/run/.containerenv"]
        .iter()
        .any(|marker| std::path::Path::new(marker).exists());
    let init = std::fs::read_to_string("/proc/1/comm").unwrap_or_default();
    let own_init = !matches!(init.trim(), "systemd" | "init" | "launchd");
    let container = marker && own_init;
    if !container {
        skip(
            test,
            "it kills or removes what the session's Shell runs on, so it runs only in a disposable container with its own PID namespace, never on a real session",
        );
    }
    container
}

/// `true` when the test runs under one of the `profiles`. Without any harness the run exits 3 after
/// the `UNRUN` line; under another profile it prints the line and returns `false` (the caller returns).
pub fn require_profile(test: &str, profiles: &[&str]) -> bool {
    let env = std::env::var("TESSERA_TEST_ENV").ok();
    match unrun_line(test, profiles, env.as_deref()) {
        None => true,
        Some(line) => {
            mark_unrun(&line);
            let _ = writeln!(std::io::stderr(), "{line}");
            if env.is_none() {
                crate::report::exit_unrun(&line);
                crate::runner::report_single_unrun();
                std::process::exit(EXIT_UNRUN);
            }
            false
        }
    }
}

/// A test that needs `tool` (or a service) the host lacks: prints the `UNRUN` line and exits 3, never returns.
pub fn unrun(test: &str, tool: &str, reason: &str) {
    exit_unrun(test, tool, reason);
}

/// A test that takes the focus or the keyboard, or puts a tile in the Dock: prints the `UNRUN` line and exits 3 before
/// it opens anything, unless `TESSERA_DISPOSABLE_DESKTOP=1` says that nobody works on this desktop.
pub fn needs_disposable_desktop(test: &str) {
    if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
        exit_unrun(
            test,
            "TESSERA_DISPOSABLE_DESKTOP=1",
            "a person can work on this desktop",
        );
    }
}

/// Like [`unrun`], usable in a match arm that must not return.
pub fn exit_unrun(test: &str, tool: &str, reason: &str) -> ! {
    skip(test, &format!("{reason} (needs {tool})"));
    crate::report::exit_unrun(&format!("{reason} (needs {tool})"));
    crate::runner::report_single_unrun();
    std::process::exit(EXIT_UNRUN);
}

/// Whether `list` (the value of `TESSERA_REQUIRE_TOOLS`: comma-separated tools, or `all`) names `tool`.
#[must_use]
pub fn tool_listed(list: Option<&str>, tool: &str) -> bool {
    list.is_some_and(|list| {
        list.split(',')
            .map(str::trim)
            .any(|name| name == "all" || name == tool)
    })
}

/// Whether CI requires `tool` through `TESSERA_REQUIRE_TOOLS`.
#[must_use]
pub fn tool_required(tool: &str) -> bool {
    tool_listed(std::env::var("TESSERA_REQUIRE_TOOLS").ok().as_deref(), tool)
}

/// Whether `tool` launches from `PATH`, probed with `--version` (a bare launch would start it).
#[must_use]
pub fn tool_installed(tool: &str) -> bool {
    std::process::Command::new(tool)
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok()
}

/// Whether the live-session harness exported `TESSERA_TEST_ENV` to this process.
#[must_use]
pub fn under_test_env() -> bool {
    std::env::var_os("TESSERA_TEST_ENV").is_some()
}

const RERUN_MARKER: &str = "TESSERA_TEST_RERUN";

/// `true` in the child process [`rerun_with_env`] started: the test body runs for real there.
#[must_use]
pub fn is_rerun() -> bool {
    std::env::var_os(RERUN_MARKER).is_some()
}

/// Runs this test binary again with `args`, its environment given as `envs` (set) and `removed`
/// (unset), and waits for it. A test that needs another process environment never changes its own:
/// when [`is_rerun`] is false it prepares what the child needs, calls this, asserts the status and
/// returns; the child runs the body.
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
        .env(RERUN_MARKER, "1");
    for (key, value) in envs {
        child.env(key, value);
    }
    for key in removed {
        child.env_remove(key);
    }
    child.status().expect("the child run starts")
}

/// Start the exact Nextest case on its own bus before it opens any connections. It gets a runtime
/// directory of its own as well: the bus starts services there, and in the directory of the desktop
/// they would replace the accessibility bus of the person who is logged in.
/// Re-entering avoids changing the environment of a multithreaded Rust process.
/// The supervisor owns the daemon and stops it even when the case panics.
#[cfg(target_os = "linux")]
pub fn private_session_bus(test: &str) {
    use std::os::unix::fs::{DirBuilderExt, symlink};
    use std::{env, fs, path::Path, process};

    const OUTER: &str = "TESSERA_OUTER_SESSION_BUS";
    let address = env::var_os("DBUS_SESSION_BUS_ADDRESS").unwrap_or_default();
    if let Some(outer) = env::var_os(OUTER) {
        if address.is_empty() || address == outer {
            unrun(test, "dbus-run-session", "no fresh bus address");
        }
        return;
    }
    if env::var_os("NEXTEST").is_none() || !env::args_os().any(|arg| arg == "--exact") {
        unrun(test, "nextest", "private bus requires one exact test");
    }
    let own = env::temp_dir().join(format!("tessera-bus-{}", process::id()));
    let status = fs::DirBuilder::new()
        .mode(0o700)
        .create(&own)
        .and_then(|()| {
            // The compositor of the session is found by a name in the runtime directory.
            if let (Some(runtime), Some(display)) = (
                env::var_os("XDG_RUNTIME_DIR"),
                env::var_os("WAYLAND_DISPLAY"),
            ) && !Path::new(&display).is_absolute()
            {
                symlink(Path::new(&runtime).join(&display), own.join(&display))?;
            }
            process::Command::new("dbus-run-session")
                .arg("--")
                .arg(env::current_exe()?)
                .args(env::args_os().skip(1))
                .env(OUTER, address)
                .env("XDG_RUNTIME_DIR", &own)
                .env_remove("AT_SPI_BUS_ADDRESS")
                .status()
        });
    // The services of the bus end a moment after it, and until then a file system of theirs is
    // mounted in the directory.
    for _ in 0..100 {
        if fs::remove_dir_all(&own).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    match status {
        Ok(status) if status.code() == Some(127) => {
            unrun(test, "dbus-run-session", "session startup failed");
        }
        Ok(status) => process::exit(status.code().unwrap_or(1)),
        Err(error) => unrun(test, "dbus-run-session", &error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::{tool_listed, unrun_line};

    #[test]
    fn a_profile_matches_whole_and_a_prefix_does_not() {
        assert!(
            unrun_line("x", &["x11"], None)
                .unwrap()
                .contains("TESSERA_TEST_ENV unset")
        );
        assert_eq!(unrun_line("x", &["x11"], Some("x11:12")), None);
        assert!(unrun_line("x", &["x11"], Some("x11-extra:12")).is_some());
    }

    #[test]
    fn tool_list_accepts_exact_names_or_all() {
        assert!(tool_listed(Some("python, all"), "zsh"));
        assert!(tool_listed(Some("python, zsh"), "zsh"));
        assert!(!tool_listed(Some("python3"), "python"));
        assert!(!tool_listed(None, "python"));
    }
}
