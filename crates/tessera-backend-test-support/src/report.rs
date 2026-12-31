// SPDX-License-Identifier: GPL-3.0-or-later
//! Machine-readable results for native test runners.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::time::Duration;
thread_local! {
    static ACTIVE: std::cell::RefCell<Option<(String, String, std::time::Instant)>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn exit_unrun(reason: &str) {
    ACTIVE.with_borrow_mut(|active| {
        if let Some((suite, name, start)) = active.take()
            && let Some(mut report) = Report::without_plan(&suite).expect("cannot open test report")
        {
            let failure =
                crate::live_session::take_failure().map(|name| format!("inner case {name} failed"));
            let outcome = failure
                .as_deref()
                .map_or(Outcome::Unrun(reason), Outcome::Failed);
            report
                .case(&name, outcome, start.elapsed())
                .expect("cannot write test report case");
        }
    });
}

pub(crate) fn clear_case() {
    ACTIVE.with_borrow_mut(|active| *active = None);
}

/// The case a program with one case at a time reports: the one of `scenarios` that follows
/// `--ignored` on the command line, else `own`, the name of the program. A name the program does not
/// have ends the process with 2, before its default case could run under that name.
#[must_use]
pub fn scenario(own: &'static str, scenarios: &[&'static str]) -> &'static str {
    scenario_in(std::env::args().skip(1), own, scenarios).unwrap_or_else(|unknown| {
        eprintln!("{own}: unknown scenario {unknown}; nothing was run");
        std::process::exit(2);
    })
}

fn scenario_in(
    args: impl IntoIterator<Item = String>,
    own: &'static str,
    scenarios: &[&'static str],
) -> Result<&'static str, String> {
    let asked = args
        .into_iter()
        .skip_while(|arg| arg != "--ignored")
        .find(|arg| !arg.starts_with('-'));
    let Some(asked) = asked else { return Ok(own) };
    let known = scenarios.iter().chain([&own]).find(|name| **name == asked);
    known.copied().ok_or(asked)
}

/// An append-only report for one suite.
pub struct Report {
    file: File,
    suite: String,
}

/// The outcome of a selected case.
pub enum Outcome<'a> {
    Passed,
    Failed(&'a str),
    Unrun(&'a str),
}

impl Report {
    #[cfg(test)]
    pub(crate) fn for_test(file: File, suite: &str) -> Self {
        Self {
            file,
            suite: suite.to_owned(),
        }
    }
    pub(crate) fn begin_case(&self, name: &str) {
        ACTIVE.with_borrow_mut(|active| {
            *active = Some((
                self.suite.clone(),
                name.to_owned(),
                std::time::Instant::now(),
            ))
        });
    }
    /// Opens the requested report and writes the selected-case plan.
    pub fn from_env(suite: &str, cases: &[&str]) -> io::Result<Option<Self>> {
        let Some(mut report) = Self::without_plan(suite)? else {
            return Ok(None);
        };
        report
            .write(&serde_json::json!({"v": 1, "type": "plan", "suite": suite, "cases": cases}))?;
        Ok(Some(report))
    }

    pub(crate) fn without_plan(suite: &str) -> io::Result<Option<Self>> {
        let Some(path) = std::env::var_os("TESSERA_TEST_REPORT") else {
            return Ok(None);
        };
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Some(Self {
            file,
            suite: suite.to_owned(),
        }))
    }

    pub(crate) fn append_case_file(&mut self, path: &std::path::Path) -> io::Result<bool> {
        let bytes = std::fs::read(path)?;
        if bytes.is_empty() {
            return Ok(false);
        }
        self.file.write_all(&bytes)?;
        self.file.flush()?;
        Ok(true)
    }

    /// Appends and flushes one completed case.
    pub fn case(&mut self, name: &str, outcome: Outcome<'_>, duration: Duration) -> io::Result<()> {
        let mut record = serde_json::json!({
            "v": 1, "type": "case", "suite": self.suite, "name": name,
            "ms": duration.as_millis(),
        });
        let (result, reason) = match outcome {
            Outcome::Passed => ("passed", None),
            Outcome::Failed(reason) => ("failed", Some(reason)),
            Outcome::Unrun(reason) => ("unrun", Some(reason)),
        };
        record["result"] = result.into();
        if let Some(reason) = reason {
            record["reason"] = reason.into();
        }
        self.write(&record)
    }

    fn write(&mut self, value: &serde_json::Value) -> io::Result<()> {
        let mut line = serde_json::to_vec(value)?;
        line.push(b'\n');
        self.file.write_all(&line)?;
        self.file.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome, Report};
    use std::fs::OpenOptions;
    use std::time::Duration;

    #[test]
    fn case_records_escape_names_and_distinguish_outcomes() {
        let path = std::env::temp_dir().join(format!(
            "tessera-report-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let file = OpenOptions::new()
            .create_new(true)
            .append(true)
            .open(&path)
            .unwrap();
        let mut report = Report {
            file,
            suite: "package::target".to_owned(),
        };
        report.write(&serde_json::json!({"v": 1, "type": "plan", "suite": "package::target", "cases": ["a\"b", "missing"]})).unwrap();
        report
            .case("a\"b", Outcome::Passed, Duration::from_millis(4))
            .unwrap();
        report
            .case(
                "bad",
                Outcome::Failed("failure\tmessage"),
                Duration::from_millis(6),
            )
            .unwrap();
        report
            .case(
                "missing",
                Outcome::Unrun("missing\nservice"),
                Duration::from_millis(8),
            )
            .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let records: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(records[0]["cases"], serde_json::json!(["a\"b", "missing"]));
        assert_eq!(records[1]["name"], "a\"b");
        assert_eq!(records[1]["result"], "passed");
        assert!(records[1].get("reason").is_none());
        assert_eq!(records[2]["result"], "failed");
        assert_eq!(records[2]["reason"], "failure\tmessage");
        assert_eq!(records[3]["result"], "unrun");
        assert_eq!(records[3]["reason"], "missing\nservice");
        drop(report);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_known_scenario_reports_under_its_own_name_and_an_unknown_one_is_refused() {
        let name = |args: &[&str]| {
            super::scenario_in(args.iter().map(|&arg| arg.into()), "tool", &["app_start"])
        };
        assert_eq!(name(&["--ignored", "app_start"]), Ok("app_start"));
        assert_eq!(name(&["--ignored", "tool"]), Ok("tool"));
        assert_eq!(name(&["--ignored", "--nocapture"]), Ok("tool"));
        assert_eq!(name(&["--desktop=KDE"]), Ok("tool"));
        assert_eq!(name(&["--ignored", "other"]), Err("other".to_owned()));
    }

    #[test]
    fn runner_fails_when_report_cannot_be_opened() {
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "runner::tests::single_case::runner_fixture",
                "--nocapture",
            ])
            .env("TESSERA_RUNNER_FIXTURE", "pass")
            .env("TESSERA_TEST_REPORT", std::env::temp_dir())
            .env_remove("TESSERA_RUNNER_CHILD")
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("cannot write test report plan"));
        assert!(!String::from_utf8_lossy(&output.stdout).contains("case result: ok"));
    }
}
