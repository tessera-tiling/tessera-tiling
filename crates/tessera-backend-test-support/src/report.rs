// SPDX-License-Identifier: GPL-3.0-or-later
//! Machine-readable results for native test runners.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::time::Duration;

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
    /// Opens the requested report and writes the selected-case plan.
    pub fn from_env(suite: &str, cases: &[&str]) -> io::Result<Option<Self>> {
        let Some(path) = std::env::var_os("TESSERA_TEST_REPORT") else {
            return Ok(None);
        };
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        let mut report = Self {
            file,
            suite: suite.to_owned(),
        };
        report
            .write(&serde_json::json!({"v": 1, "type": "plan", "suite": suite, "cases": cases}))?;
        Ok(Some(report))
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
        assert_eq!(records[2]["result"], "unrun");
        assert_eq!(records[2]["reason"], "missing\nservice");
        drop(report);
        std::fs::remove_file(path).unwrap();
    }
}
