// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared runner of the `harness = false` native test binaries (Tier 4).
//!
//! libtest never gives a test the process main thread, which AppKit, Qt and the macOS Accessibility
//! client need. One binary per host loop mode lists its cases here; `run_cases` runs each in a child
//! process of its own (see [`run_cases`]), so a case owns a main thread and no case sees another's
//! windows. The command line is the part of libtest's that `cargo test` and `cargo nextest` use:
//! `--list`, `--exact`, `--skip` and name filters; `--ignored` and `--nocapture` reach the cases, which read
//! the arguments themselves. An option the runner does not know stops the run: a case that it should have
//! left out could act on the session of the user.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;
use std::sync::OnceLock;

use crate::live_session::EXIT_UNRUN;

/// One case of a runner: its name and the body, which panics to fail.
pub type Case = (&'static str, fn());

/// What the command line asks of a runner.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub list: bool,
    pub exact: bool,
    pub filters: Vec<String>,
    pub skips: Vec<String>,
    /// The first option the runner does not know, or one without its value.
    pub unknown: Option<String>,
}

impl Selection {
    /// Reads the arguments after the binary name; the options of libtest that change no selection have no effect.
    #[must_use]
    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Self {
        let mut selection = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--list" => selection.list = true,
                "--exact" => selection.exact = true,
                "--skip" => match args.next() {
                    Some(name) => selection.skips.push(name),
                    None => selection.unknown = Some(arg),
                },
                // These carry a value in the next argument.
                "--test-threads" | "--format" | "--color" => {
                    args.next();
                }
                flag if flag.starts_with("--skip=") => {
                    selection.skips.push(flag["--skip=".len()..].to_owned());
                }
                "--ignored" | "--include-ignored" | "--nocapture" | "--no-capture"
                | "--show-output" | "--quiet" | "-q" => {}
                flag if ["--test-threads=", "--format=", "--color="]
                    .iter()
                    .any(|known| flag.starts_with(known)) => {}
                flag if flag.starts_with('-') => {
                    selection.unknown.get_or_insert(arg);
                }
                _ => selection.filters.push(arg),
            }
        }
        selection
    }

    /// Whether the case `name` is selected.
    #[must_use]
    pub fn selects(&self, name: &str) -> bool {
        (self.filters.is_empty() || self.filters.iter().any(|filter| self.matches(filter, name)))
            && !self.skips.iter().any(|skip| self.matches(skip, name))
    }

    /// The filters that select none of `cases`: a case that runs sub-cases of its own narrows
    /// them with these, never with the name the runner selected the case by.
    #[must_use]
    pub fn sub_filters(&self, cases: &[&str]) -> Vec<String> {
        self.filters
            .iter()
            .filter(|filter| !cases.iter().any(|name| self.matches(filter, name)))
            .cloned()
            .collect()
    }

    fn matches(&self, filter: &str, name: &str) -> bool {
        if self.exact {
            name == filter
        } else {
            name.contains(filter)
        }
    }
}

/// The names of the cases of the running binary, set by [`run_cases`].
static CASES: OnceLock<Vec<&'static str>> = OnceLock::new();
static SINGLE_CASE: OnceLock<&'static str> = OnceLock::new();

/// The command-line filters of the sub-cases of the running case: those that select no case
/// of the binary (see [`Selection::sub_filters`]). Empty when the run names no sub-case, so a
/// case started by its own name runs all its sub-cases.
#[must_use]
pub fn sub_filters() -> Vec<String> {
    Selection::parse(std::env::args().skip(1)).sub_filters(CASES.get().map_or(&[], Vec::as_slice))
}

/// Marks the child process that runs exactly one case.
const CHILD: &str = "TESSERA_RUNNER_CHILD";
/// Seconds a case may run before the runner kills it; `TESSERA_RUNNER_CASE_TIMEOUT` overrides.
const CASE_TIMEOUT_SECONDS: u64 = 180;

/// Runs the selected `cases` and returns the process exit code: 2 for an option the runner does not
/// know, 1 when a case failed, else 3 when a case could not run (a missing precondition), else 0.
///
/// Each case runs in its own child process, the test binary run again with `--exact <case>`: an
/// AppKit or Qt application is process-global state (windows, activation policy, run loop), so the
/// cases of one binary must not share it, yet every case still gets a main thread of its own and the
/// crate links once. A case that outlives its timeout is killed and counts as failed. A run that
/// selects one case runs it in this process.
pub fn run_cases(package: &str, binary: &str, cases: &[Case]) -> ExitCode {
    let _ = CASES.set(cases.iter().map(|(name, _)| *name).collect());
    let selection = Selection::parse(std::env::args().skip(1));
    if let Some(option) = &selection.unknown {
        eprintln!("{binary}: unknown option or missing value: {option}; no case was run");
        return ExitCode::from(2);
    }
    let selected: Vec<_> = cases
        .iter()
        .filter(|(name, _)| selection.selects(name))
        .collect();
    if selection.list {
        for (name, _) in selected {
            println!("{name}: test");
        }
        return ExitCode::SUCCESS;
    }
    let suite = format!("{package}::{binary}");
    let mut report = if std::env::var_os(CHILD).is_some() {
        crate::report::Report::without_plan(&suite)
    } else {
        crate::report::Report::from_env(
            &suite,
            &selected.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
        )
    }
    .expect("cannot write test report plan");
    // A single selected case needs no isolation: it runs in this process, which is what a host
    // started through LaunchServices (`open --args <case> --exact`) must do to stay the one it started.
    if std::env::var_os(CHILD).is_some() {
        return run_in_child(&selected, report.as_mut());
    }
    if selected.len() == 1 {
        let _ = SINGLE_CASE.set(selected[0].0);
        let result = run_in_child(&selected, report.as_mut());
        if result == ExitCode::SUCCESS {
            println!("case {} ... ok", selected[0].0);
            print_summary(1, 0, 0);
        } else if result == ExitCode::from(3) {
            println!("case {} ... UNRUN", selected[0].0);
            print_summary(0, 0, 1);
        } else {
            println!("case {} ... FAILED", selected[0].0);
            print_summary(0, 1, 0);
        }
        return result;
    }
    let forwarded: Vec<String> = std::env::args()
        .skip(1)
        .filter(|arg| arg == "--ignored" || arg == "--nocapture")
        .collect();
    let timeout = std::env::var("TESSERA_RUNNER_CASE_TIMEOUT")
        .ok()
        .and_then(|seconds| seconds.parse().ok())
        .unwrap_or(CASE_TIMEOUT_SECONDS);
    println!("running {} cases of {binary}", selected.len());
    let (mut failed, mut unrun) = (Vec::new(), Vec::new());
    for (name, _) in &selected {
        let outcome = run_child(name, &forwarded, timeout, report.as_mut());
        match outcome {
            Outcome::Passed => println!("case {name} ... ok"),
            Outcome::Unrun => {
                println!("case {name} ... UNRUN");
                unrun.push(*name);
            }
            Outcome::Failed(why) => {
                println!("case {name} ... FAILED ({why})");
                failed.push(*name);
            }
        }
    }
    print_summary(
        selected.len() - failed.len() - unrun.len(),
        failed.len(),
        unrun.len(),
    );
    if !failed.is_empty() {
        println!("failures:\n    {}", failed.join("\n    "));
        ExitCode::FAILURE
    } else if unrun.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(3)
    }
}

fn print_summary(passed: usize, failed: usize, unrun: usize) {
    println!(
        "case result: {}. {passed} passed; {failed} failed; {unrun} unrun",
        if failed == 0 { "ok" } else { "FAILED" }
    );
}

pub(crate) fn report_single_unrun() {
    if let Some(name) = SINGLE_CASE.get() {
        println!("case {name} ... UNRUN");
        print_summary(0, 0, 1);
        let _ = std::io::Write::flush(&mut std::io::stdout());
    }
}

enum Outcome {
    Passed,
    Unrun,
    Failed(String),
}

fn run_in_child(selected: &[&Case], mut report: Option<&mut crate::report::Report>) -> ExitCode {
    for (name, case) in selected {
        let started = std::time::Instant::now();
        let _ = crate::live_session::take_unrun();
        let _ = crate::live_session::take_failure();
        if let Some(report) = &report {
            report.begin_case(name);
        }
        let result = catch_unwind(AssertUnwindSafe(case));
        crate::report::clear_case();
        let skipped = crate::live_session::take_unrun();
        let inner_failure = crate::live_session::take_failure();
        let failed = result.is_err() || (report.is_some() && inner_failure.is_some());
        if let Some(report) = &mut report {
            let failure = inner_failure.map_or_else(
                || {
                    result
                        .as_ref()
                        .err()
                        .map(|payload| {
                            payload
                                .downcast_ref::<String>()
                                .map(String::as_str)
                                .or_else(|| payload.downcast_ref::<&str>().copied())
                                .unwrap_or("case panicked")
                                .to_owned()
                        })
                        .unwrap_or_default()
                },
                |inner| format!("inner case {inner} failed"),
            );
            let outcome = if failed {
                crate::report::Outcome::Failed(&failure)
            } else if let Some(reason) = &skipped {
                crate::report::Outcome::Unrun(reason)
            } else {
                crate::report::Outcome::Passed
            };
            report
                .case(name, outcome, started.elapsed())
                .expect("cannot write test report case");
        }
        if failed {
            return ExitCode::FAILURE;
        }
        if skipped.is_some() && report.is_some() {
            return ExitCode::from(3);
        }
    }
    ExitCode::SUCCESS
}

fn run_child(
    name: &str,
    forwarded: &[String],
    timeout: u64,
    mut report: Option<&mut crate::report::Report>,
) -> Outcome {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let started = std::time::Instant::now();
    let child_report = report.as_ref().map(|_| {
        let mut path = std::env::var_os("TESSERA_TEST_REPORT").expect("report path");
        path.push(format!(
            ".case-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let path = std::path::PathBuf::from(path);
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .expect("cannot create child report");
        path
    });
    let mut command = std::process::Command::new(std::env::current_exe().expect("the test binary"));
    command
        .args(["--exact", name])
        .args(forwarded)
        .env(CHILD, "1");
    if let Some(path) = &child_report {
        command.env("TESSERA_TEST_REPORT", path);
    }
    let mut outcome = match command.spawn() {
        Err(error) => Outcome::Failed(format!("cannot start: {error}")),
        Ok(mut child) => {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout);
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        break match status.code() {
                            Some(0) => Outcome::Passed,
                            Some(code) if code == EXIT_UNRUN => Outcome::Unrun,
                            other => Outcome::Failed(format!("exit {other:?}")),
                        };
                    }
                    Ok(None) if std::time::Instant::now() >= deadline => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break Outcome::Failed(format!("killed after {timeout} s"));
                    }
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
                    Err(error) => break Outcome::Failed(format!("wait: {error}")),
                }
            }
        }
    };
    if let (Some(report), Some(path)) = (&mut report, child_report) {
        let written = report
            .append_case_file(&path)
            .expect("cannot append child report");
        std::fs::remove_file(path).expect("cannot remove child report");
        if !written {
            let result = match &outcome {
                Outcome::Passed => crate::report::Outcome::Unrun("case ended without a result"),
                Outcome::Unrun => crate::report::Outcome::Unrun("case prerequisite unavailable"),
                Outcome::Failed(why) => crate::report::Outcome::Failed(why),
            };
            report
                .case(name, result, started.elapsed())
                .expect("cannot write test report case");
            if matches!(outcome, Outcome::Passed) {
                outcome = Outcome::Unrun;
            }
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::Selection;

    fn parse(args: &[&str]) -> Selection {
        Selection::parse(args.iter().map(|arg| (*arg).to_owned()))
    }

    #[test]
    fn a_filter_matches_a_substring_and_exact_matches_the_whole_name() {
        assert!(parse(&["headings"]).selects("a11y_headings_ax"));
        assert!(!parse(&["headings", "--exact"]).selects("a11y_headings_ax"));
        assert!(parse(&["a11y_headings_ax", "--exact"]).selects("a11y_headings_ax"));
        assert!(parse(&[]).selects("anything"));
    }

    #[test]
    fn a_skipped_case_does_not_run() {
        for args in [&["--skip", "accent"][..], &["--skip=accent"]] {
            assert!(!parse(args).selects("accent_well_click"));
            assert!(parse(args).selects("notices"));
        }
        assert!(!parse(&["accent", "--skip", "accent"]).selects("accent_well_click"));
    }

    #[test]
    fn an_option_that_is_not_known_is_kept_for_the_refusal() {
        for (args, unknown) in [
            (
                &["--no-such-option", "accent"][..],
                Some("--no-such-option"),
            ),
            (&["--shuffle"], Some("--shuffle")),
            (&["--skip"], Some("--skip")),
            (&["--list", "--format", "terse", "--ignored"], None),
            (&["--exact", "a", "--nocapture", "--test-threads=1"], None),
        ] {
            assert_eq!(parse(args).unknown.as_deref(), unknown, "{args:?}");
        }
    }

    #[test]
    fn the_name_that_selects_a_case_is_no_filter_of_its_sub_cases() {
        let cases = ["preferences_new_pages", "preferences_narrow_form"];
        assert!(
            parse(&["--exact", "preferences_new_pages"])
                .sub_filters(&cases)
                .is_empty()
        );
        assert!(parse(&["preferences_new"]).sub_filters(&cases).is_empty());
        assert_eq!(
            parse(&["preferences_new_pages", "language_sends", "--exact"]).sub_filters(&cases),
            ["language_sends"]
        );
        assert!(parse(&["--skip", "x"]).sub_filters(&cases).is_empty());
    }

    #[test]
    fn libtest_flags_with_values_do_not_become_filters() {
        let selection = parse(&[
            "--test-threads",
            "1",
            "--nocapture",
            "--list",
            "--format",
            "terse",
        ]);
        assert!(selection.list);
        assert!(selection.filters.is_empty());
    }

    #[test]
    fn single_cases_report_pass_failure_and_unrun() {
        fn pass() {}
        fn fail() {
            panic!("boom");
        }
        fn skip() {
            crate::live_session::mark_unrun("missing display");
        }
        let path = std::env::temp_dir().join(format!(
            "tessera-runner-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let file = std::fs::OpenOptions::new()
            .create_new(true)
            .append(true)
            .open(&path)
            .unwrap();
        let mut report = crate::report::Report::for_test(file, "pkg::bin");
        let cases: &[super::Case] = &[("pass", pass), ("fail", fail), ("skip", skip)];
        let refs: Vec<&super::Case> = cases.iter().collect();
        assert_eq!(
            super::run_in_child(&refs[0..1], Some(&mut report)),
            std::process::ExitCode::SUCCESS
        );
        assert_eq!(
            super::run_in_child(&refs[1..2], Some(&mut report)),
            std::process::ExitCode::FAILURE
        );
        assert_eq!(
            super::run_in_child(&refs[2..3], Some(&mut report)),
            std::process::ExitCode::from(3)
        );
        let text = std::fs::read_to_string(&path).unwrap();
        let records: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(records[0]["result"], "passed");
        assert!(records[0].get("reason").is_none());
        assert_eq!(records[1]["result"], "failed");
        assert_eq!(records[2]["result"], "unrun");
        assert_eq!(records[2]["reason"], "missing display");
        drop(report);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    #[ignore = "child fixture for report_process_outcomes"]
    fn report_fixture() {
        let mode = std::env::var("TESSERA_REPORT_FIXTURE").expect("fixture mode");
        let mut report = crate::report::Report::from_env("fixture::cases", &["case"])
            .unwrap()
            .unwrap();
        fn killed() {
            use std::io::Write as _;
            println!("REPORT_FIXTURE_READY");
            std::io::stdout().flush().unwrap();
            loop {
                std::thread::park();
            }
        }
        fn pass() {}
        fn fail() {
            if std::panic::catch_unwind(|| {
                assert_eq!(std::env::var("TESSERA_REPORT_FIXTURE").unwrap(), "expected")
            })
            .is_err()
            {
                crate::live_session::mark_failure("assertion failure");
            }
        }
        fn panic_case() {
            panic!("synthetic panic");
        }
        fn skip() {
            crate::live_session::mark_unrun("missing fixture prerequisite");
        }
        fn exit_skip() {
            crate::live_session::exit_unrun("case", "fixture", "unavailable");
        }
        let case: super::Case = (
            "case",
            match mode.as_str() {
                "pass" => pass,
                "fail" => fail,
                "panic" => panic_case,
                "skip" => skip,
                "exit_skip" => exit_skip,
                "killed" => killed,
                _ => panic!("unknown fixture mode"),
            },
        );
        let outcome = super::run_in_child(&[&case], Some(&mut report));
        let expected = match mode.as_str() {
            "pass" => std::process::ExitCode::SUCCESS,
            "skip" => std::process::ExitCode::from(3),
            _ => std::process::ExitCode::FAILURE,
        };
        assert_eq!(outcome, expected);
    }

    #[test]
    fn report_process_outcomes_and_interrupted_plan() {
        use std::io::{BufRead as _, BufReader};
        use std::process::{Command, Stdio};
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "tessera-report-process-{}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir(&dir).unwrap();
        for (mode, expected) in [
            ("pass", "passed"),
            ("fail", "failed"),
            ("panic", "failed"),
            ("skip", "unrun"),
            ("exit_skip", "unrun"),
            ("killed", ""),
        ] {
            let path = dir.join(format!("{mode}.jsonl"));
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "runner::tests::report_fixture",
                    "--ignored",
                    "--nocapture",
                ])
                .env("TESSERA_REPORT_FIXTURE", mode)
                .env("TESSERA_TEST_REPORT", &path)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            if mode == "killed" {
                let mut stdout = BufReader::new(child.stdout.take().unwrap());
                let mut line = String::new();
                loop {
                    line.clear();
                    assert_ne!(
                        stdout.read_line(&mut line).unwrap(),
                        0,
                        "fixture ended before it wrote its plan"
                    );
                    if line.contains("REPORT_FIXTURE_READY") {
                        break;
                    }
                }
                child.kill().unwrap();
                child.wait().unwrap();
            } else {
                let output = child.wait_with_output().unwrap();
                if mode == "exit_skip" {
                    assert_eq!(output.status.code(), Some(3));
                } else {
                    assert!(
                        output.status.success(),
                        "fixture {mode}: {}",
                        String::from_utf8_lossy(&output.stderr)
                    );
                }
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let records: Vec<serde_json::Value> = text
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            assert_eq!(records[0]["type"], "plan");
            assert_eq!(records[0]["cases"], serde_json::json!(["case"]));
            if mode == "killed" {
                assert_eq!(records.len(), 1, "an interrupted case has no outcome");
            } else {
                assert_eq!(records.len(), 2);
                assert_eq!(records[1]["result"], expected);
                assert!(records[1]["ms"].is_u64());
                if mode == "pass" {
                    assert!(records[1].get("reason").is_none());
                } else {
                    assert!(
                        records[1]["reason"]
                            .as_str()
                            .is_some_and(|reason| !reason.is_empty())
                    );
                    let reason = records[1]["reason"].as_str().unwrap();
                    match mode {
                        "fail" => assert!(reason.contains("assertion failure")),
                        "panic" => assert!(reason.contains("synthetic panic")),
                        "skip" => assert!(reason.contains("missing fixture prerequisite")),
                        "exit_skip" => assert!(reason.contains("unavailable (needs fixture)")),
                        _ => unreachable!(),
                    }
                }
            }
            std::fs::remove_file(path).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
    }
}
