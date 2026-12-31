// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{live_session, runner};
use std::process::{Command, ExitCode};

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
            "profile" => {
                live_session::require_profile("fixture", &["fixture"]);
            }
            _ => unreachable!(),
        }
    }
    let case = if std::env::var("TESSERA_RUNNER_FIXTURE").as_deref() == Ok("no-match") {
        "another_case"
    } else {
        "runner::tests::single_case::runner_fixture"
    };
    let code = runner::run_cases("fixture", "fixture", &[(case, body)]);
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
        ("pass", true, 0, ""),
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
