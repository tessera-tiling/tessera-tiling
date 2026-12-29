// SPDX-License-Identifier: GPL-3.0-or-later
use crate::common;
use std::process::Command;

/// The notification centre has the notice: Windows accepted it from the program and the runtime
/// files that ship with it.
#[test]
#[ignore = "live session: sends a system notice"]
fn windows_keeps_a_notice_of_tessera() {
    if !common::test_env::require_profile("windows_notice_live", &["windows"]) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("notice.ps1");
    std::fs::write(&script, include_str!("notice.ps1")).unwrap();
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
        )
        .arg(dir.path())
        .output()
        .expect("PowerShell");
    let said = String::from_utf8_lossy(&output.stdout);
    println!("{said}");
    assert!(
        output.status.success() && said.contains("notice kept"),
        "{}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}
