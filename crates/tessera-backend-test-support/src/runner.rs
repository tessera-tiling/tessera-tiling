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
/// case started by its own name runs all its sub-cases. Such a run is `UNRUN` when nothing in it
/// failed: it leaves sub-cases out, or the name is wrong.
#[must_use]
pub fn sub_filters() -> Vec<String> {
    CASES.get().map_or_else(Vec::new, |cases| {
        Selection::parse(std::env::args().skip(1)).sub_filters(cases)
    })
}

/// Why the case that just ended is no pass, when it is none.
fn unrun_reason() -> Option<String> {
    crate::live_session::take_unrun().or_else(|| {
        let names = sub_filters();
        (!names.is_empty()).then(|| {
            let reason = format!("only the sub-cases of these names ran: {}", names.join(" "));
            eprintln!("{}", crate::live_session::skip_line("runner", &reason));
            reason
        })
    })
}

/// Marks the child process that runs exactly one case.
const CHILD: &str = "TESSERA_RUNNER_CHILD";
/// Seconds a case may run before the runner kills it; `TESSERA_RUNNER_CASE_TIMEOUT` overrides.
const CASE_TIMEOUT_SECONDS: u64 = 180;

/// Why nothing may start, with the exit code: a name for no case (2), or a run without a case (3).
/// With one case selected, the other names can be those of its sub-cases (see [`sub_filters`]).
fn refusal(selection: &Selection, cases: &[&str]) -> Option<(u8, String)> {
    let selected = cases.iter().filter(|name| selection.selects(name)).count();
    let unknown = selection.sub_filters(cases);
    if selected != 1 && !unknown.is_empty() {
        Some((2, format!("no case matches {}", unknown.join(" "))))
    } else if selected == 0 {
        Some((
            3,
            "UNRUN: the command line leaves out every case".to_owned(),
        ))
    } else {
        None
    }
}

/// The one of `cases` that the command line names in full; else the exit code and the text of a run
/// that starts nothing: the list (0), or no name, a wrong one or more than one (2).
fn choose<'a>(selection: &Selection, cases: &[&'a str]) -> Result<&'a str, (i32, String)> {
    if selection.list {
        return Err((0, format!("the cases: {}", cases.join(" "))));
    }
    let named = match selection.filters.as_slice() {
        [name] if selection.unknown.is_none() && selection.selects(name) => {
            cases.iter().find(|case| *case == name)
        }
        _ => None,
    };
    named.copied().ok_or_else(|| {
        let why = "name one case and no unknown option; nothing was run. The cases:";
        (2, format!("{why} {}", cases.join(" ")))
    })
}

/// The case that the command line of `binary` names, for a program that must not start a case nobody
/// asked for: its session can move the windows of a person. Without a full name it ends the process.
///
/// The list goes to stderr. Nextest reads stdout and starts each name that it finds there, so with an
/// empty stdout `cargo nextest run --test 'smoke_*'` starts no case of such a program.
#[must_use]
pub fn named_case<'a>(binary: &str, cases: &[&'a str]) -> &'a str {
    named(&Selection::parse(std::env::args().skip(1)), binary, cases)
}

fn named<'a>(selection: &Selection, binary: &str, cases: &[&'a str]) -> &'a str {
    choose(selection, cases).unwrap_or_else(|(code, text)| {
        eprintln!("{binary}: {text}");
        std::process::exit(code)
    })
}

/// The scenario that the environment variable `variable` asks for, or `None` when it is not set. A text
/// that is not exactly one of `known`, also an empty one, fails the case: call this before it starts
/// anything.
#[must_use]
pub fn scenario(variable: &str, known: &[&'static str]) -> Option<&'static str> {
    let asked = std::env::var_os(variable)?;
    Some(one_of(&asked.to_string_lossy(), known).unwrap_or_else(|| {
        panic!("{variable}={asked:?} is none of {known:?}; nothing was started")
    }))
}

fn one_of(asked: &str, known: &[&'static str]) -> Option<&'static str> {
    known.iter().copied().find(|name| *name == asked)
}

/// Runs the selected `cases` and returns the process exit code: 2 for an option the runner does not
/// know or for a name that matches no case, 1 when a case failed, else 3 when a case could not run (a
/// missing precondition) or no case was left to run, else 0. A report only records these results.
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
    if let Some((code, why)) = refusal(&selection, CASES.get().map_or(&[], Vec::as_slice)) {
        eprintln!("{why}; {binary}: no case was run");
        return ExitCode::from(code);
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
        print_single(result);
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

/// The closing lines of a run of one case; a child process has none.
fn print_single(result: ExitCode) {
    let Some(name) = SINGLE_CASE.get() else {
        return;
    };
    let (word, passed, failed, unrun) = if result == ExitCode::SUCCESS {
        ("ok", 1, 0, 0)
    } else if result == ExitCode::from(3) {
        ("UNRUN", 0, 0, 1)
    } else {
        ("FAILED", 0, 1, 0)
    };
    println!("case {name} ... {word}");
    print_summary(passed, failed, unrun);
}

/// Ends the process of the running case. A failed inner case wins over `unrun`, and that over a pass.
pub(crate) fn exit_case(unrun: Option<&str>) -> ! {
    use crate::report::Outcome;
    let failure =
        crate::live_session::take_failure().map(|name| format!("inner case {name} failed"));
    let (outcome, code) = match (&failure, unrun) {
        (Some(failure), _) => (Outcome::Failed(failure), 1),
        (None, Some(reason)) => (Outcome::Unrun(reason), 3),
        (None, None) => (Outcome::Passed, 0),
    };
    crate::report::end_case(outcome);
    print_single(ExitCode::from(code));
    let _ = std::io::Write::flush(&mut std::io::stdout());
    std::process::exit(code.into());
}

/// Ends the process of a case that has passed but whose run loop never returns to the runner.
pub fn exit_passed() -> ! {
    exit_case(unrun_reason().as_deref())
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
        let skipped = unrun_reason();
        let inner_failure = crate::live_session::take_failure();
        let failed = result.is_err() || inner_failure.is_some();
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
        if skipped.is_some() {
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
    let outcome = match command.spawn() {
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
                // The case ended its own process with 0, which is a pass without a report too.
                Outcome::Passed => crate::report::Outcome::Passed,
                Outcome::Unrun => crate::report::Outcome::Unrun("case prerequisite unavailable"),
                Outcome::Failed(why) => crate::report::Outcome::Failed(why),
            };
            report
                .case(name, result, started.elapsed())
                .expect("cannot write test report case");
        }
    }
    outcome
}

#[cfg(test)]
mod tests;
