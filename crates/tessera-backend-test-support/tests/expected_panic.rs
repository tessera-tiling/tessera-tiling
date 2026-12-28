// SPDX-License-Identifier: GPL-3.0-or-later
use std::process::{Command, Output};
use tessera_backend_test_support::expected_panic::expect_refusal;

fn child(mode: &str) -> Output {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_probe", "--nocapture"])
        .env("TESSERA_EXPECTED_PANIC_PROBE", mode)
        .output()
        .unwrap()
}

#[test]
fn child_probe() {
    let Ok(mode) = std::env::var("TESSERA_EXPECTED_PANIC_PROBE") else {
        return;
    };
    match mode.as_str() {
        "expected" => {
            expect_refusal("expected refusal", || panic!("expected refusal"));
        }
        "accepted" => {
            expect_refusal("expected refusal", || {});
        }
        "unexpected" => {
            expect_refusal("expected refusal", || panic!("unrelated failure"));
        }
        "concurrent" => {
            expect_refusal("expected refusal", || {
                let _ = std::thread::spawn(|| panic!("other thread failure")).join();
                panic!("expected refusal");
            });
        }
        _ => panic!("unknown probe"),
    }
}

#[test]
fn expected_refusal_does_not_print() {
    let output = child("expected");
    assert!(output.status.success());
    assert!(
        output.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn accepted_control_fails() {
    let output = child("accepted");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("negative control was accepted"));
}

#[test]
fn unexpected_panic_prints_and_fails() {
    let output = child("unexpected");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("unrelated failure"));
    assert!(stderr.contains("stack backtrace:"));
}

#[test]
fn another_threads_panic_still_prints() {
    let output = child("concurrent");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success());
    assert!(stderr.contains("other thread failure"));
    assert!(!stderr.contains("expected refusal"));
}
