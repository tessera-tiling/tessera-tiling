// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Selection, choose, one_of};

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
fn a_program_that_needs_a_name_starts_nothing_without_it() {
    let cases = ["move_live", "move_live_back"];
    let chosen = |args: &[&str]| choose(&parse(args), &cases).map_err(|(code, _)| code);
    for args in [
        &["move_live"][..],
        &["--ignored", "move_live", "--nocapture"],
        &["--test-threads", "1", "--exact", "move_live"],
    ] {
        assert_eq!(chosen(args), Ok("move_live"), "{args:?}");
    }
    for args in [
        &[][..],
        &[""],
        &["--ignored"],
        &["move"],
        &["move_liv"],
        &["move_live", "move_live_back"],
        &["move_live", "--no-such-option"],
        &["move_live", "--skip", "move_live"],
    ] {
        assert_eq!(chosen(args), Err(2), "{args:?}");
    }
    for args in [
        &["--list"][..],
        &["--list", "--format", "terse", "move_live"],
    ] {
        let listed = Err((0, "the cases: move_live move_live_back".to_owned()));
        assert_eq!(choose(&parse(args), &cases), listed, "{args:?}");
    }
}

#[test]
fn only_its_exact_name_chooses_a_scenario() {
    let known = ["1", "read", "fixed_width"];
    for name in known {
        assert_eq!(one_of(name, &known), Some(name));
    }
    for asked in ["", "fixed-width", "Read", " read", "0", "fixed_width,read"] {
        assert_eq!(one_of(asked, &known), None, "{asked:?}");
    }
}

#[test]
fn list_fixture() {
    if std::env::var_os("TESSERA_LIST_FIXTURE").is_some() {
        super::named(&parse(&["--list"]), "program", &["move_live"]);
    }
}

/// Nextest starts every name that a program lists on stdout.
#[test]
fn the_list_of_a_program_that_needs_a_name_leaves_stdout_empty() {
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "runner::tests::list_fixture", "--nocapture"])
        .env("TESSERA_LIST_FIXTURE", "1")
        .output()
        .unwrap();
    let [stdout, stderr] = [output.stdout, output.stderr].map(|b| String::from_utf8(b).unwrap());
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("program: the cases: move_live"), "{stderr}");
    assert!(!stdout.contains("move_live"), "{stdout}");
}

#[test]
fn a_run_with_a_wrong_name_or_no_case_does_not_start() {
    let cases = ["accent_well", "accent_chip", "notices"];
    for (args, code) in [
        (&[][..], None),
        (&["accent"], None),
        (&["notices", "a_sub_case"], None),
        (&["notices", "accent"], None),
        (&["typo"], Some(2)),
        (&["accent", "typo"], Some(2)),
        (&["accent", "--skip", "accent"], Some(3)),
        (&["--skip", "accent", "--skip", "notices"], Some(3)),
    ] {
        let refused = super::refusal(&parse(args), &cases).map(|(code, _)| code);
        assert_eq!(refused, code, "{args:?}");
    }
    let empty = super::refusal(&parse(&[]), &[]).map(|(code, _)| code);
    assert_eq!(empty, Some(3), "a binary without a case");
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
    // A program that writes its own report, without the runner.
    if mode.starts_with("own") {
        report.begin_case("case");
        if mode == "own_record" {
            let outcome = crate::report::Outcome::Unrun("unavailable (needs fixture)");
            report
                .case("case", outcome, std::time::Duration::ZERO)
                .unwrap();
        }
        crate::live_session::exit_unrun("case", "fixture", "unavailable");
    }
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
        ("own_exit", "unrun"),
        ("own_record", "unrun"),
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
            if matches!(mode, "exit_skip" | "own_exit" | "own_record") {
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
                    "exit_skip" | "own_exit" | "own_record" => {
                        assert!(reason.contains("unavailable (needs fixture)"))
                    }
                    _ => unreachable!(),
                }
            }
        }
        std::fs::remove_file(path).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
}

mod expected_panic;
mod single_case;
