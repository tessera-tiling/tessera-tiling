// SPDX-License-Identifier: GPL-3.0-or-later
//! What every Qt test binary shares: libtest cannot run tests that start Qt (Qt wants the
//! process's main thread, and one application per process), so each binary is a plain `main`
//! over one table of tests, and skips with an `UNRUN` line, never a silent pass, when the host
//! cannot run it.
//!
//! The support is layered by what a binary uses, because a binary that includes a helper it never
//! calls fails the lint: `base` (this file) is the `runtime` binary's, `host` adds what a binary
//! that owns its Qt application needs (`x11`), and `mod` adds the window fixtures (`qt_ui`).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::time::Duration;

use tessera_ui_qt::platform::shim;

/// Defines the test functions it wraps and the module's `TESTS` table of them, each named by its
/// module path and function: a test left out of the table cannot exist, because the table is
/// made from the definitions.
macro_rules! qt_tests {
    ($($(#[$meta:meta])* fn $name:ident() $body:block)+) => {
        $($(#[$meta])* fn $name() $body)+

        pub const TESTS: &[(&str, fn())] = &[
            $((concat!(module_path!(), "::", stringify!($name)), $name as fn())),+
        ];
    };
}
pub(crate) use qt_tests;

#[path = "unrun.rs"]
pub mod unrun;

/// The directories Qt looks for QML modules in.
fn import_paths() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = ["QML_IMPORT_PATH", "QML2_IMPORT_PATH"]
        .iter()
        .filter_map(std::env::var_os)
        .flat_map(|value| std::env::split_paths(&value).collect::<Vec<_>>())
        .collect();
    if let Ok(output) = Command::new("qmake6")
        .args(["-query", "QT_INSTALL_QML"])
        .output()
    {
        let text = String::from_utf8_lossy(&output.stdout);
        if !text.trim().is_empty() {
            paths.push(PathBuf::from(text.trim()));
        }
    }
    paths
}

/// Whether the QML module `module` (`org/kde/kirigami`) is installed.
pub fn module_installed(module: &str) -> bool {
    import_paths()
        .iter()
        .any(|root| root.join(module).join("qmldir").is_file())
}

/// Whether the xcb platform runs on the private X server of the live-session harness: the script
/// exports the server it started as `TESSERA_TEST_DISPLAY`, and `DISPLAY` must be that very
/// server (other profiles set `TESSERA_TEST_ENV` too, and the host's `DISPLAY` may be the user's).
fn on_private_x11_for(
    platform: &str,
    test_env: Option<&std::ffi::OsStr>,
    test_display: Option<&std::ffi::OsStr>,
    display: Option<&std::ffi::OsStr>,
) -> bool {
    platform == "xcb"
        && test_env.is_some()
        && test_display.is_some_and(|d| !d.is_empty())
        && display == test_display
}

/// Whether the process environment asks for the private X server on `xcb`.
pub fn on_private_x11() -> bool {
    on_private_x11_for(
        &std::env::var("QT_QPA_PLATFORM").unwrap_or_default(),
        std::env::var_os("TESSERA_TEST_ENV").as_deref(),
        std::env::var_os("TESSERA_TEST_DISPLAY").as_deref(),
        std::env::var_os("DISPLAY").as_deref(),
    )
}

/// Why the tests that start Qt cannot run here, if they cannot.
pub fn unrun_reason() -> Option<unrun::Unrun> {
    use unrun::Unrun::{Profile, Tool};
    // The tests open windows: only the offscreen platform keeps them off a real desktop, or the
    // wayland platform inside the private compositor the `kwin-wayland` live session starts.
    let platform = std::env::var("QT_QPA_PLATFORM").unwrap_or_default();
    let private_kwin =
        std::env::var("TESSERA_TEST_ENV").is_ok_and(|e| e.starts_with("kwin-wayland:"));
    if platform != "offscreen" && !on_private_x11() && !(platform == "wayland" && private_kwin) {
        return Some(Profile(
            "set QT_QPA_PLATFORM=offscreen (the windows must not open on a desktop)".to_owned(),
        ));
    }
    for module in ["org/kde/kirigami", "org/kde/kirigamiaddons/formcard"] {
        if !module_installed(module) {
            return Some(Tool(format!("the QML module {module} is not installed")));
        }
    }
    None
}

/// Runs the event loop for a moment so queued QML work (bindings, delegates) finishes.
pub fn settle() {
    shim::process_events(Duration::from_millis(150));
}

/// Runs the event loop in short turns until `done` holds, for at most ten seconds (a host under
/// load builds delegates late); whether it did. A queued answer needs as many turns as it takes,
/// not a fixed wait.
pub fn until(done: impl Fn() -> bool) -> bool {
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        if done() {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        shim::process_events(Duration::from_millis(10));
    }
}

/// The longest one test may take before the run fails (a passing one needs seconds).
const TEST_DEADLINE: Duration = Duration::from_secs(180);

/// Runs `tests` one by one in libtest's format; the exit code is a failure when one failed.
///
/// Follows libtest's arguments: `--list` lists, `--ignored` runs only ignored tests (there are
/// none), `--skip NAME` and positional filters match by substring, `--exact` by whole name.
///
/// `after_each`: the shim never destroys a window, so one process holding hundreds of tests
/// would keep every window of every test alive (and slow each later event loop); the tests that
/// own their windows have them destroyed after each test.
fn selected_tests<'a>(all: &[(&'a str, fn())]) -> (Vec<(&'a str, fn())>, bool) {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    let exact = has("--exact");
    let matches = |name: &str, pattern: &str| {
        if exact {
            name == pattern
        } else {
            name.contains(pattern)
        }
    };
    let mut filters = Vec::new();
    let mut skips = Vec::new();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--skip" => skips.extend(rest.next()),
            // Flags that take a value in libtest; the harness has no use for it.
            "--test-threads" | "--format" | "--color" | "--logfile" => {
                rest.next();
            }
            flag if flag.starts_with("--") => {}
            filter => filters.push(filter),
        }
    }
    let tests: Vec<(&str, fn())> = all
        .iter()
        .filter(|(name, _)| {
            (filters.is_empty() || filters.iter().any(|f| matches(name, f)))
                && !skips.iter().any(|s| matches(name, s))
        })
        // No test here is marked `#[ignore]`.
        .filter(|_| !has("--ignored"))
        .copied()
        .collect();
    (tests, has("--list"))
}

fn selected_skips<'a>(skips: &'a [(&'a str, String)]) -> Vec<(&'a str, &'a str)> {
    let names: Vec<(&str, fn())> = skips
        .iter()
        .map(|(name, _)| (*name, (|| {}) as fn()))
        .collect();
    let (selected, _) = selected_tests(&names);
    selected
        .into_iter()
        .filter_map(|(name, _)| {
            skips
                .iter()
                .find(|(candidate, _)| *candidate == name)
                .map(|(_, reason)| (name, reason.as_str()))
        })
        .collect()
}

pub fn report_unrun_with_skips(
    binary: &str,
    all: &[(&str, fn())],
    skips: &[(&str, String)],
    reason: &str,
) {
    if std::env::var_os("TESSERA_TEST_REPORT").is_none() {
        return;
    }
    let (tests, list) = selected_tests(all);
    if list {
        return;
    }
    let skipped = selected_skips(skips);
    let names: Vec<_> = tests
        .iter()
        .map(|(name, _)| *name)
        .chain(skipped.iter().map(|(name, _)| *name))
        .collect();
    if let Some(mut report) = tessera_ui_test_support::report::Report::from_env(
        &format!("{}::{binary}", env!("CARGO_PKG_NAME")),
        &names,
    )
    .expect("cannot write test report plan")
    {
        for (name, why) in tests.iter().map(|(name, _)| (*name, reason)).chain(skipped) {
            report
                .case(
                    name,
                    tessera_ui_test_support::report::Outcome::Unrun(why),
                    Duration::ZERO,
                )
                .expect("cannot write test report case");
        }
    }
}
pub fn report_unrun(binary: &str, all: &[(&str, fn())], reason: &str) {
    report_unrun_with_skips(binary, all, &[], reason);
}

pub fn run(binary: &str, all: &[(&str, fn())], after_each: Option<fn()>) -> ExitCode {
    run_with_skips(binary, all, &[], after_each)
}

pub fn run_with_skips(
    binary: &str,
    all: &[(&str, fn())],
    skips: &[(&str, String)],
    after_each: Option<fn()>,
) -> ExitCode {
    let (tests, list) = selected_tests(all);
    if list {
        for (name, _) in &tests {
            println!("{name}: test");
        }
        return ExitCode::SUCCESS;
    }
    let tests = &tests[..];
    let skipped = selected_skips(skips);
    let names: Vec<_> = tests
        .iter()
        .map(|(name, _)| *name)
        .chain(skipped.iter().map(|(name, _)| *name))
        .collect();
    let mut report = tessera_ui_test_support::report::Report::from_env(
        &format!("{}::{binary}", env!("CARGO_PKG_NAME")),
        &names,
    )
    .expect("cannot write test report plan");
    if let Some(report) = &mut report {
        for (name, reason) in skipped {
            report
                .case(
                    name,
                    tessera_ui_test_support::report::Outcome::Unrun(reason),
                    Duration::ZERO,
                )
                .expect("cannot write test report case");
        }
    }
    let mut failed = Vec::new();
    let mut unrun = 0;
    println!("running {} tests", tests.len());
    for (name, test) in tests {
        // Named before it runs, so a test that never returns is still identified.
        {
            use std::io::Write as _;
            print!("test {name} ... ");
            let _ = std::io::stdout().flush();
        }
        // The event loop runs on this thread, so a test stuck in it can only be ended from
        // outside: the watchdog fails the run, naming the test, instead of hanging the gate.
        let (finished, watchdog) = std::sync::mpsc::channel::<()>();
        let hung = (*name).to_owned();
        std::thread::spawn(move || {
            if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
                watchdog.recv_timeout(TEST_DEADLINE)
            {
                println!("FAILED\n\n{hung} did not finish within {TEST_DEADLINE:?}");
                std::process::exit(1);
            }
        });
        let started = std::time::Instant::now();
        let skipped_before = unrun::skipped();
        let outcome = catch_unwind(AssertUnwindSafe(test));
        drop(finished);
        if let Some(after_each) = after_each {
            after_each();
        }
        if let Some(report) = &mut report {
            let reason = unrun::take_reason();
            let failure = match &outcome {
                Err(payload) => format!(
                    "{name}: {}",
                    payload
                        .downcast_ref::<String>()
                        .map(String::as_str)
                        .or_else(|| payload.downcast_ref::<&str>().copied())
                        .unwrap_or("case panicked")
                ),
                Ok(()) => String::new(),
            };
            let result = match &outcome {
                Err(_) => tessera_ui_test_support::report::Outcome::Failed(&failure),
                Ok(()) if unrun::skipped() > skipped_before => {
                    tessera_ui_test_support::report::Outcome::Unrun(
                        reason.as_deref().unwrap_or("prerequisite unavailable"),
                    )
                }
                Ok(()) => tessera_ui_test_support::report::Outcome::Passed,
            };
            report
                .case(name, result, started.elapsed())
                .expect("cannot write test report case");
        }
        match outcome {
            Ok(()) if unrun::skipped() > skipped_before => {
                unrun += 1;
                println!("UNRUN");
            }
            Ok(()) => println!("ok ({:.2?})", started.elapsed()),
            Err(_) => {
                println!("FAILED");
                failed.push(*name);
            }
        }
    }
    shim::flush_deferred_deletes();
    let passed = tests.len() - failed.len() - unrun;
    if failed.is_empty() {
        let missing = unrun::tool_skipped() > 0;
        let result = if missing { "UNRUN" } else { "ok" };
        println!("\ntest result: {result}. {passed} passed; 0 failed; {unrun} UNRUN");
        if missing {
            ExitCode::from(3)
        } else {
            ExitCode::SUCCESS
        }
    } else {
        println!("\nfailures: {failed:?}");
        println!(
            "\ntest result: FAILED. {passed} passed; {} failed; {unrun} UNRUN",
            failed.len()
        );
        ExitCode::FAILURE
    }
}
