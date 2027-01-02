// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "windows")]
//! Tier 4: the real `tessera` binary on an interactive Windows desktop. Every test is `#[ignore]`d and guarded by the live-session harness.

#[allow(unused_imports)]
use tessera_app_test_support::harness as common;
use tessera_backend_test_support::windows_live;

#[path = "smoke_windows/swap_card_live.rs"]
mod swap_card_live;
#[path = "smoke_shared/swap_offer.rs"]
#[allow(dead_code)] // The HUD reader of the shared scenario is for Linux only.
mod swap_offer;
#[path = "smoke_shared/swap_offer_acceptance.rs"]
mod swap_offer_acceptance;
#[path = "smoke_windows/swap_offer_live.rs"]
mod swap_offer_live;
#[path = "smoke_windows/windows_contrast_live.rs"]
mod windows_contrast_live;
#[path = "smoke_windows/windows_drag_retile_live.rs"]
mod windows_drag_retile_live;
#[path = "smoke_windows/windows_multi_output_live.rs"]
mod windows_multi_output_live;

#[path = "smoke_windows/windows_first_start_live.rs"]
mod windows_first_start_live;

#[path = "smoke_windows/windows_notice_live.rs"]
mod windows_notice_live;
#[path = "smoke_windows/windows_update_live.rs"]
mod windows_update_live;

#[test]
#[ignore = "live session: starts Remote Desktop Connection and packaged Paint"]
fn working_set_system_applications() {
    use tessera_backend_test_support::live_session::{
        needs_disposable_desktop, require_profile, unrun,
    };
    const TEST: &str = "working_set_system_applications";
    if !require_profile(TEST, &["windows"]) {
        unrun(TEST, "profile", "requires Windows");
    }
    needs_disposable_desktop(TEST);
    let dir = tempfile::tempdir().unwrap();
    let saved = tessera_app_test_support::launcher::windows_system_session();
    tessera_config::write_session(dir.path(), &saved).unwrap();
    let read = tessera_config::read_session(dir.path(), &saved.name).unwrap();
    assert_eq!(read, saved);
    let script = dir.path().join("applications.ps1");
    std::fs::write(&script, include_str!("smoke_windows/applications.ps1")).unwrap();
    let result = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(script)
        .args(read.entries.iter().map(|entry| &entry.app.value))
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&result.stdout);
    if result.status.code() == Some(3) {
        unrun(TEST, "AppsFolder", &log);
    }
    assert!(
        result.status.success(),
        "{log} {}",
        String::from_utf8_lossy(&result.stderr)
    );
    for entry in read.entries {
        assert!(
            log.lines()
                .any(|line| line == format!("closed {}", entry.app.value)),
            "{log}"
        );
    }
}
