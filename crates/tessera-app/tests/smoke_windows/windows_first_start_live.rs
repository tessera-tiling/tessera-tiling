// SPDX-License-Identifier: GPL-3.0-or-later
#[test]
#[ignore = "private desktop with two test windows"]
fn first_start_keeps_both_frames_until_answered() {
    tessera_app_test_support::test_env::require_disposable_login();
    let config = std::env::var("XDG_CONFIG_HOME")
        .unwrap_or_default()
        .replace('/', "\\")
        .to_ascii_lowercase();
    assert!(
        !config.starts_with(r"c:\tessera-ci\iso-"),
        "first start requires vm-win"
    );
    super::windows_drag_retile_live::run("windows_first_start_live", "welcome");
}
