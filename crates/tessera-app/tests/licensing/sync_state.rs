// SPDX-License-Identifier: GPL-3.0-or-later
//! The local sync state under `<state>/sync/`: settings, the machine id, and the
//! `base/` and `conflicts/` folders. None of it is ever synced.

use std::path::PathBuf;

use tessera_app::platform::machine_id_bits;
use tessera_app_test_support::{assert_eq, assert_ne};
use tessera_config::sync_state::{SyncSettings, SyncState, SyncStateError};
use tessera_core::sync::folder::is_machine_id;

#[test]
fn opening_creates_the_base_and_conflicts_folders() {
    let state = tempfile::tempdir().unwrap();
    let sync = state.path().join("sync");

    let opened = SyncState::open(&sync).unwrap();

    assert_eq!(opened.base_dir(), sync.join("base"));
    assert_eq!(opened.conflicts_dir(), sync.join("conflicts"));
    assert!(opened.base_dir().is_dir());
    assert!(opened.conflicts_dir().is_dir());
}

#[test]
fn settings_default_until_saved_then_round_trip() {
    let state = tempfile::tempdir().unwrap();
    let sync = SyncState::open(&state.path().join("sync")).unwrap();
    assert_eq!(sync.settings().unwrap(), SyncSettings::default());
    let chosen = SyncSettings {
        folder: Some(PathBuf::from("/home/ana/Sync")),
        machine_label: "desk".to_owned(),
        enabled: true,
    };

    sync.save_settings(&chosen).unwrap();

    assert_eq!(sync.settings().unwrap(), chosen);
    let names: Vec<_> = std::fs::read_dir(state.path().join("sync"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".json") || name.starts_with('.'))
        .collect();
    assert_eq!(names, vec!["settings.json".to_owned()]);
}

#[test]
fn malformed_settings_are_an_error_and_stay_on_disk() {
    let state = tempfile::tempdir().unwrap();
    let sync = SyncState::open(&state.path().join("sync")).unwrap();
    let file = state.path().join("sync/settings.json");
    std::fs::write(&file, b"{ not json").unwrap();

    assert!(matches!(sync.settings(), Err(SyncStateError::Malformed(_))));
    assert_eq!(std::fs::read(&file).unwrap(), b"{ not json");
}

#[test]
fn the_machine_id_is_made_once_from_random_bits() {
    let state = tempfile::tempdir().unwrap();
    let sync = SyncState::open(&state.path().join("sync")).unwrap();

    let first = sync.machine_id(|| Ok([0xab; 16])).unwrap();
    let again = sync.machine_id(|| Ok([0x01; 16])).unwrap();

    assert_eq!(first, "ab".repeat(16));
    assert_eq!(again, first);
    assert_eq!(
        std::fs::read_to_string(state.path().join("sync/machine-id")).unwrap(),
        first
    );
}

#[test]
fn an_unreadable_machine_id_is_replaced() {
    let state = tempfile::tempdir().unwrap();
    let sync = SyncState::open(&state.path().join("sync")).unwrap();
    std::fs::write(state.path().join("sync/machine-id"), b"not-an-id").unwrap();

    assert_eq!(sync.machine_id(|| Ok([0x0f; 16])).unwrap(), "0f".repeat(16));
}

#[test]
fn the_platform_gives_fresh_random_bits() {
    let first = machine_id_bits().unwrap();
    let second = machine_id_bits().unwrap();

    assert_ne!(first, second);
    let hex: String = first.iter().map(|byte| format!("{byte:02x}")).collect();
    assert!(is_machine_id(&hex));
}

#[cfg(unix)]
#[test]
fn a_denied_read_preserves_the_machine_id() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let sync = SyncState::open(dir.path()).unwrap();
    let path = dir.path().join("machine-id");
    let original = sync.machine_id(|| Ok([1; 16])).unwrap();
    let file = std::fs::File::open(&path).unwrap();
    let permissions = file.metadata().unwrap().permissions();
    file.set_permissions(std::fs::Permissions::from_mode(0))
        .unwrap();
    let result = sync.machine_id(|| Ok([2; 16]));
    file.set_permissions(permissions).unwrap();
    assert_eq!(
        result,
        Err(SyncStateError::Io {
            path: path.clone(),
            kind: std::io::ErrorKind::PermissionDenied
        })
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), original);
}
