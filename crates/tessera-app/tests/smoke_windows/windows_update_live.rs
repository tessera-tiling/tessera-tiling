// SPDX-License-Identifier: GPL-3.0-or-later

#[test]
#[ignore = "installs two MSI packages on a disposable Windows desktop"]
fn an_update_restarts_only_a_running_controller() {
    use tessera_backend_test_support::live_session::{
        needs_disposable_desktop, require_profile, unrun,
    };

    const TEST: &str = "an_update_restarts_only_a_running_controller";
    if !require_profile(TEST, &["windows"]) {
        return unrun(TEST, "profile", "requires Windows");
    }
    needs_disposable_desktop(TEST);
    let Some(old) = std::env::var_os("TESSERA_UPDATE_OLD_MSI") else {
        return unrun(TEST, "TESSERA_UPDATE_OLD_MSI", "requires the older MSI");
    };
    let Some(new) = std::env::var_os("TESSERA_UPDATE_NEW_MSI") else {
        return unrun(TEST, "TESSERA_UPDATE_NEW_MSI", "requires the newer MSI");
    };
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("update.ps1");
    std::fs::write(&script, include_str!("update.ps1")).unwrap();
    let output = std::process::Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(script)
        .arg(old)
        .arg(new)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
