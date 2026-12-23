// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::Path;

use tessera_config::{
    SESSION_FILE_MAX_BYTES, SESSION_MAX_ENTRIES, SessionFileError, delete_session, list_sessions,
    misnamed_session_files, read_session, rename_session, session_path, write_session,
};
use tessera_core::model::{IdentityField, OutputKey};
use tessera_core::saved_session::{
    AppKey, SESSION_FORMAT_VERSION, SavedSession, SessionEntry, SessionName, SlotPlacement,
    WindowStateFlags,
};

fn name(text: &str) -> SessionName {
    SessionName::new(text).unwrap()
}

fn session(text: &str, entries: usize) -> SavedSession {
    let entry = SessionEntry {
        app: AppKey {
            field: IdentityField::WmClass,
            value: "Xfce4-terminal".into(),
        },
        title_pattern: None,
        output: OutputKey::new("DP-1"),
        workspace: None,
        slot: SlotPlacement::Tiled { order: 0 },
        state: WindowStateFlags::default(),
    };
    SavedSession {
        version: SESSION_FORMAT_VERSION,
        name: name(text),
        saved_at_unix: 1_765_000_000,
        entries: vec![entry; entries],
    }
}

fn write_text(dir: &Path, stem: &str, text: &str) -> std::path::PathBuf {
    let path = session_path(dir, &name(stem));
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn a_saved_session_is_read_back_from_its_own_file() {
    let dir = tempfile::tempdir().unwrap();
    let sessions = dir.path().join("sessions");
    write_session(&sessions, &session("work", 2)).unwrap();
    assert_eq!(
        session_path(&sessions, &name("work")),
        sessions.join("work.json")
    );
    assert_eq!(
        read_session(&sessions, &name("work")).unwrap(),
        session("work", 2)
    );
}

#[cfg(unix)]
#[test]
fn a_session_file_is_readable_by_its_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    write_session(dir.path(), &session("work", 1)).unwrap();
    let mode = std::fs::metadata(dir.path().join("work.json"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn a_missing_session_is_not_found() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        read_session(dir.path(), &name("work")),
        Err(SessionFileError::NotFound(_))
    ));
}

#[test]
fn a_corrupt_file_is_refused_and_never_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_text(dir.path(), "work", "{not json");
    assert!(matches!(
        read_session(dir.path(), &name("work")),
        Err(SessionFileError::Corrupt(ref p)) if *p == path
    ));
    assert!(matches!(
        write_session(dir.path(), &session("work", 1)),
        Err(SessionFileError::Corrupt(ref p)) if *p == path
    ));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{not json");
}

#[test]
fn a_file_of_a_newer_version_is_refused_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let text = r#"{"version":3,"name":"work","saved_at_unix":1,"entries":[]}"#;
    let path = write_text(dir.path(), "work", text);
    assert!(matches!(
        read_session(dir.path(), &name("work")),
        Err(SessionFileError::Version { found: 3, .. })
    ));
    assert!(matches!(
        write_session(dir.path(), &session("work", 1)),
        Err(SessionFileError::Version { found: 3, .. })
    ));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn a_file_above_the_size_cap_is_refused_before_parsing() {
    let dir = tempfile::tempdir().unwrap();
    let padding = " ".repeat(usize::try_from(SESSION_FILE_MAX_BYTES).unwrap());
    write_text(dir.path(), "work", &format!("{padding}{{}}"));
    assert!(matches!(
        read_session(dir.path(), &name("work")),
        Err(SessionFileError::TooLarge(_))
    ));
}

#[test]
fn a_session_with_too_many_entries_is_not_written() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        write_session(dir.path(), &session("work", SESSION_MAX_ENTRIES + 1)),
        Err(SessionFileError::TooLarge(_))
    ));
    assert!(!dir.path().join("work.json").exists());
}

#[test]
fn rename_moves_the_file_and_keeps_unknown_fields() {
    let dir = tempfile::tempdir().unwrap();
    write_text(
        dir.path(),
        "work",
        r#"{"version":1,"name":"work","saved_at_unix":1,"entries":[],"note":"kept"}"#,
    );
    rename_session(dir.path(), &name("work"), &name("home")).unwrap();
    assert!(!dir.path().join("work.json").exists());
    let raw: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.path().join("home.json")).unwrap()).unwrap();
    assert_eq!(raw["note"], "kept");
    assert_eq!(
        read_session(dir.path(), &name("home")).unwrap().name,
        name("home")
    );
}

#[test]
fn rename_onto_an_existing_session_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    write_session(dir.path(), &session("work", 1)).unwrap();
    write_session(dir.path(), &session("home", 2)).unwrap();
    assert!(matches!(
        rename_session(dir.path(), &name("work"), &name("home")),
        Err(SessionFileError::Exists(_))
    ));
    assert_eq!(
        read_session(dir.path(), &name("home")).unwrap(),
        session("home", 2)
    );
    assert!(dir.path().join("work.json").exists());
}

#[test]
fn delete_removes_a_valid_session_and_needs_force_for_a_corrupt_one() {
    let dir = tempfile::tempdir().unwrap();
    write_session(dir.path(), &session("work", 1)).unwrap();
    delete_session(dir.path(), &name("work"), false).unwrap();
    assert!(!dir.path().join("work.json").exists());

    let path = write_text(dir.path(), "broken", "{not json");
    assert!(matches!(
        delete_session(dir.path(), &name("broken"), false),
        Err(SessionFileError::Corrupt(_))
    ));
    assert!(path.exists());
    delete_session(dir.path(), &name("broken"), true).unwrap();
    assert!(!path.exists());

    assert!(matches!(
        delete_session(dir.path(), &name("gone"), true),
        Err(SessionFileError::NotFound(_))
    ));
}

#[test]
fn the_session_list_is_sorted_by_name_and_keeps_unreadable_files() {
    let dir = tempfile::tempdir().unwrap();
    write_session(dir.path(), &session("work", 2)).unwrap();
    write_session(dir.path(), &session("evening", 1)).unwrap();
    write_text(dir.path(), "broken", "{ not json");
    std::fs::write(dir.path().join("Not A Name.json"), "{}").unwrap();
    std::fs::write(dir.path().join("notes.txt"), "x").unwrap();

    let listed = list_sessions(dir.path()).unwrap();

    let names: Vec<&str> = listed.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["broken", "evening", "work"]);
    assert!(matches!(listed[0].1, Err(SessionFileError::Corrupt(_))));
    assert_eq!(listed[2].1.as_ref().unwrap().entries.len(), 2);
}

#[test]
fn a_json_file_no_session_can_be_called_is_named_and_other_files_are_not() {
    let dir = tempfile::tempdir().unwrap();
    write_session(dir.path(), &session("work", 1)).unwrap();
    let long = format!("{}.json", "a".repeat(65));
    for file in [
        "work (copy).json",
        "Work.json",
        "._work.json",
        "notes.txt",
        &long,
    ] {
        std::fs::write(dir.path().join(file), "{}").unwrap();
    }
    std::fs::create_dir(dir.path().join("Old Ones.json")).unwrap();

    // One file on a disk that ignores the case of names: "Work.json" is then "work.json".
    let mut files = misnamed_session_files(dir.path());
    files.retain(|file| file != "Work.json");

    assert_eq!(files, [long.as_str(), "work (copy).json"]);
    assert!(misnamed_session_files(&dir.path().join("missing")).is_empty());
}

/// The name inside a copied file is still the one of the original.
#[test]
fn a_copied_session_file_is_a_session_of_its_own_name() {
    let dir = tempfile::tempdir().unwrap();
    write_session(dir.path(), &session("work", 1)).unwrap();
    let original = dir.path().join("work.json");
    let copy = dir.path().join("work-copy.json");
    std::fs::copy(&original, &copy).unwrap();

    let names: Vec<_> = list_sessions(dir.path())
        .unwrap()
        .into_iter()
        .map(|(_, read)| read.unwrap().name)
        .collect();

    assert_eq!(names, [name("work"), name("work-copy")]);
    assert_eq!(
        std::fs::read(&original).unwrap(),
        std::fs::read(&copy).unwrap()
    );
}

#[test]
fn a_missing_sessions_folder_lists_nothing() {
    let dir = tempfile::tempdir().unwrap();
    assert!(
        list_sessions(&dir.path().join("sessions"))
            .unwrap()
            .is_empty()
    );
}
