// SPDX-License-Identifier: GPL-3.0-or-later
use crate::expected_panic::expect_refusal;
use std::process::{Command, Output};

fn child(mode: &str) -> Output {
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "runner::tests::expected_panic::child_probe",
            "--nocapture",
        ])
        .env("TESSERA_EXPECTED_PANIC_PROBE", mode)
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&output.stdout).contains("EXPECTED_PANIC_PROBE"));
    output
}

#[test]
fn child_probe() {
    let Ok(mode) = std::env::var("TESSERA_EXPECTED_PANIC_PROBE") else {
        return;
    };
    println!("EXPECTED_PANIC_PROBE");
    std::io::Write::flush(&mut std::io::stdout()).unwrap();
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
        "caught" => {
            expect_refusal("expected refusal", || {
                let _ = std::panic::catch_unwind(|| panic!("caught inner panic"));
                panic!("expected refusal");
            });
        }
        "double" => {
            struct Bomb;
            impl Drop for Bomb {
                fn drop(&mut self) {
                    panic!("panic in destructor");
                }
            }
            expect_refusal("expected refusal", || {
                let _bomb = Bomb;
                panic!("first unwind panic");
            });
        }
        "replacement-text" | "replacement-opaque" | "replacement-same" => {
            expect_refusal("expected refusal", || {
                let _ = std::panic::catch_unwind(|| panic!("expected refusal"));
                match mode.as_str() {
                    "replacement-text" => std::panic::resume_unwind(Box::new("different failure")),
                    "replacement-opaque" => std::panic::resume_unwind(Box::new(7_u32)),
                    _ => std::panic::resume_unwind(Box::new(String::from("expected refusal"))),
                }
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

#[test]
fn caught_inner_panic_does_not_count_as_a_clean_refusal() {
    let output = child("caught");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("caught inner panic"), "{stderr}");
    assert!(stderr.contains("expected refusal"), "{stderr}");
}

#[test]
fn panic_during_unwind_prints_both_panics() {
    let output = child("double");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("first unwind panic"), "{stderr}");
    assert!(stderr.contains("panic in destructor"), "{stderr}");
}

#[test]
fn substituted_panic_payload_must_match_the_recorded_message() {
    for mode in ["replacement-text", "replacement-opaque"] {
        let output = child(mode);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{mode} was accepted");
        assert!(stderr.contains("expected refusal"), "{mode}: {stderr}");
    }
    let same = child("replacement-same");
    assert!(same.status.success());
    assert!(same.stderr.is_empty());
}
