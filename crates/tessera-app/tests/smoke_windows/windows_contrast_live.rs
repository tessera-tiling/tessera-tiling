// SPDX-License-Identifier: GPL-3.0-or-later
use crate::common;
use std::process::Command;

/// The program keeps running and its Preferences window answers while Windows changes the contrast
/// theme, in each colour scheme.
#[test]
#[ignore = "live desktop: run through scripts/contrast-supervisor.ps1"]
fn the_program_survives_contrast_switches() {
    if !common::test_env::require_profile("windows_contrast_live", &["windows"]) {
        return;
    }
    assert_eq!(
        std::env::var("TESSERA_CONTRAST_SUPERVISED").as_deref(),
        Ok("1"),
        "run through scripts/contrast-supervisor.ps1"
    );
    crate::windows_live::wait_for_clear_desktop();
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("contrast.ps1");
    std::fs::write(&script, include_str!("contrast.ps1")).unwrap();
    let output = Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg(env!("CARGO_BIN_EXE_tessera"))
        .arg(dir.path())
        .output()
        .expect("PowerShell");
    let said = String::from_utf8_lossy(&output.stdout);
    println!("{said}");
    assert!(
        output.status.success() && said.contains("survived auto light dark"),
        "{}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
}
