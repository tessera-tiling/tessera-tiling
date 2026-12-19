// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera sync` through the core binary, which has no folder sync.

#[cfg(any(target_os = "linux", target_os = "macos"))]
use super::tessera_cmd;
#[cfg(any(target_os = "linux", target_os = "macos"))]
use predicates::prelude::*;

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn every_sync_command_is_unavailable_in_the_core_build() {
    let home = tempfile::tempdir().expect("tempdir");
    let folder = home.path().join("Sync");
    std::fs::create_dir_all(&folder).expect("folder");
    let refusal = tessera_i18n::Localizer::with_locale("en").text("error-command-unavailable");

    for words in [
        vec!["sync", "set-folder", folder.to_str().unwrap()],
        vec!["sync", "now"],
        vec!["sync", "resolve", "focus-follows-mouse", "--take", "remote"],
        vec!["sync", "status"],
        vec!["sync", "disable"],
    ] {
        tessera_cmd(home.path())
            .args(&words)
            .assert()
            .code(1)
            .stdout(predicate::str::is_empty())
            .stderr(predicate::str::contains(refusal.as_str()));
    }
    assert_eq!(std::fs::read_dir(&folder).expect("folder").count(), 0);
}
