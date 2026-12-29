// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! Tier 4: the preferences page against real virtual displays on a macOS desktop (needs
//! `TESSERA_DISPLAY_LIVE=1` and `TESSERA_VDISPLAY_BIN`). Every test is `#[ignore]`d.

#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

#[path = "smoke_macos/macos_monitor_hotplug_live.rs"]
mod macos_monitor_hotplug_live;

#[path = "smoke_shared/restore.rs"]
mod restore;

#[test]
#[ignore = "only in a disposable logged-in test account with Accessibility"]
fn put_windows_back_live() {
    use tessera_backend_macos::client::{AxClient, SystemAxClient};
    use tessera_backend_test_support::own_windows::{OwnWindows, tiles_only};
    assert_eq!(
        std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref(),
        Ok("1")
    );
    let client = SystemAxClient::new();
    assert!(client.is_process_trusted());
    let mut own = OwnWindows::default();
    let pid = own.open(&["put-back"]);
    std::thread::sleep(std::time::Duration::from_secs(2));
    let list = client.windows().unwrap();
    let window = list.iter().find(|w| w.pid == Some(pid)).unwrap();
    assert!(
        !window.app_id.is_empty()
            && list
                .iter()
                .all(|w| w.app_id != window.app_id || w.pid == Some(pid))
    );
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join("Library/Application Support/Tessera");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("tessera.yml"), tiles_only(&window.app_id)).unwrap();
    restore::exercise(
        || {
            let mut cmd = std::process::Command::new(tessera_app_test_support::harness::cli::cli_test_binary().to_str().expect("UTF-8 executable path"));
            cmd.env("HOME", home.path())
                .env("CFFIXED_USER_HOME", home.path());
            cmd
        },
        || client.window(window.window_id).unwrap().frame,
        || {},
    );
}
