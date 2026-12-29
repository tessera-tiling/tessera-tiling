// SPDX-License-Identifier: GPL-3.0-or-later

use std::process::{Command, ExitCode};
use tessera_backend_test_support::{live_session, runner};

#[test]
fn runner_fixture() {
    if std::env::var_os("TESSERA_RUNNER_FIXTURE").is_none() {
        return;
    }
    fn body() {
        match std::env::var("TESSERA_RUNNER_FIXTURE").unwrap().as_str() {
            "pass" => {}
            "fail" => panic!("fixture failure"),
            "unrun" => live_session::exit_unrun("fixture", "tool", "missing"),
            "profile" => {
                live_session::require_profile("fixture", &["fixture"]);
            }
            _ => unreachable!(),
        }
    }
    let code = runner::run_cases("fixture", &[("runner_fixture", body)]);
    std::process::exit(if code == ExitCode::SUCCESS { 0 } else { 1 });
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
        ("pass", true, 0, ""),
        ("unrun", true, 3, ""),
    ] {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", "runner_fixture", "--nocapture"])
            .env("TESSERA_RUNNER_FIXTURE", mode)
            .env_remove("TESSERA_RUNNER_CHILD")
            .env_remove("TESSERA_TEST_ENV");
        if child {
            command.env("TESSERA_RUNNER_CHILD", "1");
        }
        let output = command.output().unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(expected), "{mode}: {stdout}");
        if child {
            assert!(!stdout.contains("case result:"), "{stdout}");
            assert!(!stdout.contains("case runner_fixture ..."), "{stdout}");
        } else {
            assert!(stdout.contains(summary), "{mode}: {stdout}");
            let result = match mode {
                "pass" => "ok",
                "fail" => "FAILED",
                _ => "UNRUN",
            };
            assert!(
                stdout.contains(&format!("case runner_fixture ... {result}")),
                "{stdout}"
            );
        }
    }
}
