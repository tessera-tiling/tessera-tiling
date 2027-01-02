// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{live_session, runner};
use std::process::{Command, ExitCode};

const FIXTURE: &str = "runner::tests::single_case::runner_fixture";
const BESIDE: &str = "runner::tests::single_case::runner_fixture_beside";

/// The second case of a run of two; the child process that runs it finds it under this name.
#[test]
fn runner_fixture_beside() {
    if std::env::var_os(runner::CHILD).is_some() {
        runner_fixture();
    }
}

#[test]
fn runner_fixture() {
    if std::env::var_os("TESSERA_RUNNER_FIXTURE").is_none() {
        return;
    }
    println!("RUNNER_FIXTURE_STARTED");
    std::io::Write::flush(&mut std::io::stdout()).unwrap();
    fn body() {
        match std::env::var("TESSERA_RUNNER_FIXTURE").unwrap().as_str() {
            "pass" => {}
            "fail" => panic!("fixture failure"),
            "unrun" => live_session::exit_unrun("fixture", "tool", "missing"),
            "desktop-in-use" => live_session::needs_disposable_desktop("fixture"),
            "marked-unrun" => live_session::mark_unrun("missing fixture"),
            "inner-failure" => live_session::mark_failure("inner"),
            "inner-failure-then-unrun" => {
                live_session::mark_failure("inner");
                live_session::exit_unrun("fixture", "tool", "missing");
            }
            "exit-zero" => std::process::exit(0),
            "exit-passed" => runner::exit_passed(),
            "inner-failure-then-passed" => {
                live_session::mark_failure("inner");
                runner::exit_passed();
            }
            "profile" => {
                live_session::require_profile("fixture", &["fixture"]);
            }
            _ => unreachable!(),
        }
    }
    let case = if std::env::var("TESSERA_RUNNER_FIXTURE").as_deref() == Ok("no-match") {
        "another_case"
    } else {
        FIXTURE
    };
    let code = runner::run_cases("fixture", "fixture", &[(case, body), (BESIDE, || {})]);
    std::process::exit(if code == ExitCode::SUCCESS {
        0
    } else if code == ExitCode::from(3) {
        3
    } else if code == ExitCode::from(2) {
        2
    } else {
        1
    });
}

#[test]
fn single_case_results_are_reported_but_child_does_not_report() {
    for (mode, child, expected, summary) in [
        (
            "pass",
            false,
            0,
            "case result: ok. 1 passed; 0 failed; 0 unrun",
        ),
        (
            "fail",
            false,
            1,
            "case result: FAILED. 0 passed; 1 failed; 0 unrun",
        ),
        (
            "unrun",
            false,
            3,
            "case result: ok. 0 passed; 0 failed; 1 unrun",
        ),
        (
            "profile",
            false,
            3,
            "case result: ok. 0 passed; 0 failed; 1 unrun",
        ),
        (
            "desktop-in-use",
            false,
            3,
            "case result: ok. 0 passed; 0 failed; 1 unrun",
        ),
        (
            "marked-unrun",
            false,
            3,
            "case result: ok. 0 passed; 0 failed; 1 unrun",
        ),
        ("pass", true, 0, ""),
        ("marked-unrun", true, 3, ""),
        ("unrun", true, 3, ""),
    ] {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--exact",
                "runner::tests::single_case::runner_fixture",
                "--nocapture",
            ])
            .env("TESSERA_RUNNER_FIXTURE", mode)
            .env_remove("TESSERA_RUNNER_CHILD")
            .env_remove("TESSERA_DISPOSABLE_DESKTOP")
            .env_remove("TESSERA_TEST_ENV");
        if child {
            command.env("TESSERA_RUNNER_CHILD", "1");
        }
        let output = command.output().unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(
            stdout.contains("RUNNER_FIXTURE_STARTED"),
            "{mode}: {stdout}"
        );
        assert_eq!(output.status.code(), Some(expected), "{mode}: {stdout}");
        if child {
            assert!(!stdout.contains("case result:"), "{stdout}");
            assert!(
                !stdout.contains("case runner::tests::single_case::runner_fixture ..."),
                "{stdout}"
            );
        } else {
            assert!(stdout.contains(summary), "{mode}: {stdout}");
            let result = match mode {
                "pass" => "ok",
                "fail" => "FAILED",
                _ => "UNRUN",
            };
            assert!(
                stdout.contains(&format!(
                    "case runner::tests::single_case::runner_fixture ... {result}"
                )),
                "{stdout}"
            );
        }
    }
}

#[test]
fn a_name_that_matches_no_case_runs_nothing_and_fails() {
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "runner::tests::single_case::runner_fixture",
            "--nocapture",
        ])
        .env("TESSERA_RUNNER_FIXTURE", "no-match")
        .env_remove("TESSERA_RUNNER_CHILD")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&output.stdout).contains("case result:"));
}

#[test]
fn single_case_writes_plan_and_outcome_alongside_summary() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    for (mode, expected_status, expected_result, summary) in [
        ("pass", 0, "passed", "1 passed; 0 failed; 0 unrun"),
        ("fail", 1, "failed", "0 passed; 1 failed; 0 unrun"),
        ("unrun", 3, "unrun", "0 passed; 0 failed; 1 unrun"),
        ("marked-unrun", 3, "unrun", "0 passed; 0 failed; 1 unrun"),
    ] {
        let path = std::env::temp_dir().join(format!(
            "tessera-single-report-{}-{unique}-{mode}.jsonl",
            std::process::id()
        ));
        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "runner::tests::single_case::runner_fixture",
                "--nocapture",
            ])
            .env("TESSERA_RUNNER_FIXTURE", mode)
            .env("TESSERA_TEST_REPORT", &path)
            .env_remove("TESSERA_RUNNER_CHILD")
            .env_remove("TESSERA_TEST_ENV")
            .output()
            .unwrap();
        assert!(String::from_utf8_lossy(&output.stdout).contains("RUNNER_FIXTURE_STARTED"));
        assert_eq!(output.status.code(), Some(expected_status), "{mode}");
        assert!(String::from_utf8_lossy(&output.stdout).contains(summary));
        let records: Vec<serde_json::Value> = std::fs::read_to_string(&path)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(records.len(), 2, "{mode}: {records:?}");
        assert_eq!(records[0]["type"], "plan");
        assert_eq!(
            records[0]["cases"],
            serde_json::json!(["runner::tests::single_case::runner_fixture"])
        );
        assert_eq!(records[1]["type"], "case");
        assert_eq!(
            records[1]["name"],
            "runner::tests::single_case::runner_fixture"
        );
        assert_eq!(records[1]["result"], expected_result);
        std::fs::remove_file(path).unwrap();
    }
}

/// Runs the fixture in `mode` with `args` and returns its exit code, its `case` lines and the
/// results in its report.
fn outcome(mode: &str, args: &[&str], reported: bool) -> (Option<i32>, Vec<String>, Vec<String>) {
    let path = std::env::temp_dir().join(format!(
        "tessera-runner-outcome-{}-{mode}-{}.jsonl",
        std::process::id(),
        args.len()
    ));
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args(args)
        .arg("--nocapture")
        .env("TESSERA_RUNNER_FIXTURE", mode)
        .env_remove("TESSERA_TEST_REPORT")
        .env_remove("TESSERA_RUNNER_CHILD")
        .env_remove("TESSERA_TEST_ENV");
    if reported {
        command.env("TESSERA_TEST_REPORT", &path);
    }
    let output = command.output().unwrap();
    let lines = String::from_utf8(output.stdout).unwrap();
    // libtest can leave the name of the test in front of the line.
    let lines = lines
        .lines()
        .filter_map(|line| Some(&line[line.find("case ")?..]));
    let records = std::fs::read_to_string(&path).unwrap_or_default();
    let _ = std::fs::remove_file(&path);
    let results = records
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|record| record["type"] == "case")
        .map(|record| record["result"].as_str().unwrap().to_owned());
    (
        output.status.code(),
        lines.map(str::to_owned).collect(),
        results.collect(),
    )
}

#[test]
fn a_report_records_a_result_and_never_changes_it() {
    for (mode, code, result) in [
        ("pass", 0, "passed"),
        ("fail", 1, "failed"),
        ("inner-failure", 1, "failed"),
        ("inner-failure-then-unrun", 1, "failed"),
        ("unrun", 3, "unrun"),
        ("marked-unrun", 3, "unrun"),
        ("exit-zero", 0, "passed"),
        ("exit-passed", 0, "passed"),
        ("inner-failure-then-passed", 1, "failed"),
    ] {
        // One case runs in this process, two run in a child process each.
        for args in [&["--exact", FIXTURE][..], &[FIXTURE]] {
            let (plain, plain_lines, _) = outcome(mode, args, false);
            let (reported, lines, results) = outcome(mode, args, true);
            assert_eq!(plain, Some(code), "{mode} {args:?}");
            assert_eq!(
                (reported, lines),
                (plain, plain_lines),
                "{mode} {args:?}: with a report"
            );
            // A case that ends the one process of the run leaves its plan without a result.
            if !(mode == "exit-zero" && args.len() == 2) {
                assert_eq!(results[0], result, "{mode} {args:?}");
            }
        }
    }
}

#[test]
fn a_run_that_leaves_out_what_was_asked_for_is_no_pass() {
    for (args, code) in [
        (&[FIXTURE, "no_such_case"][..], 2),
        (&["--exact", FIXTURE, "no_such_case"], 3),
    ] {
        for (mode, reported) in [("pass", false), ("pass", true), ("exit-passed", false)] {
            assert_eq!(
                outcome(mode, args, reported).0,
                Some(code),
                "{mode} {args:?}"
            );
        }
    }
}
