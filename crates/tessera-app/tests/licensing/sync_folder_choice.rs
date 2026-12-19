// SPDX-License-Identifier: GPL-3.0-or-later
//! The folder chosen for sync: absolute, an existing directory, and outside
//! Tessera's own configuration and state folders.

use std::path::Path;

use tessera_app::platform::validate_sync_folder;
use tessera_app_test_support::assert_eq;
use tessera_core::sync::folder::SyncFolderError;

#[test]
fn a_folder_inside_the_configuration_or_state_folder_is_refused() {
    let config = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let inner = config.path().join("sync");
    std::fs::create_dir(&inner).unwrap();
    let own = [config.path(), state.path()];

    assert!(matches!(
        validate_sync_folder(&inner, &own),
        Err(SyncFolderError::InsideOwnFolder(_))
    ));
    assert!(matches!(
        validate_sync_folder(state.path(), &own),
        Err(SyncFolderError::InsideOwnFolder(_))
    ));
    assert!(matches!(
        validate_sync_folder(Path::new("relative/sync"), &own),
        Err(SyncFolderError::NotAbsolute(_))
    ));
}

#[test]
fn a_chosen_folder_must_be_an_existing_directory() {
    let chosen = tempfile::tempdir().unwrap();
    let file = chosen.path().join("file");
    std::fs::write(&file, b"").unwrap();

    assert!(matches!(
        validate_sync_folder(&file, &[]),
        Err(SyncFolderError::NotADirectory(_))
    ));
    assert!(matches!(
        validate_sync_folder(&chosen.path().join("missing"), &[]),
        Err(SyncFolderError::Io { .. })
    ));
    assert_eq!(
        validate_sync_folder(chosen.path(), &[]).unwrap(),
        chosen.path().canonicalize().unwrap()
    );
}
