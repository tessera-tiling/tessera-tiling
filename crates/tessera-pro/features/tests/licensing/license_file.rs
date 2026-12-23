// SPDX-License-Identifier: Elastic-2.0
use std::io::ErrorKind;

use tessera_pro::license_file::{
    LicenseFile, delete_license_file, move_aside, read_license_file, write_license_file_atomic,
};

#[test]
fn a_missing_file_is_absent() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        read_license_file(&dir.path().join("license.key")),
        LicenseFile::Absent
    );
}

#[test]
fn a_written_key_reads_back_as_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    write_license_file_atomic(&path, "tessera.a.b").unwrap();
    assert_eq!(
        read_license_file(&path),
        LicenseFile::Text("tessera.a.b".into())
    );
}

#[test]
fn a_write_creates_the_missing_state_folder() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state").join("license.key");
    write_license_file_atomic(&path, "tessera.a.b").unwrap();
    assert_eq!(
        read_license_file(&path),
        LicenseFile::Text("tessera.a.b".into())
    );
}

#[test]
fn a_write_replaces_the_file_whole_and_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    write_license_file_atomic(&path, &"x".repeat(4096)).unwrap();
    write_license_file_atomic(&path, "short").unwrap();
    assert_eq!(read_license_file(&path), LicenseFile::Text("short".into()));
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["license.key"]);
}

#[cfg(unix)]
#[test]
fn a_written_key_is_readable_by_its_owner_only() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, "old").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    write_license_file_atomic(&path, "tessera.a.b").unwrap();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn a_file_that_is_not_text_is_unreadable_and_left_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, [0xff, 0xfe, 0x00]).unwrap();
    assert_eq!(
        read_license_file(&path),
        LicenseFile::Unreadable(ErrorKind::InvalidData)
    );
    assert_eq!(std::fs::read(&path).unwrap(), [0xff, 0xfe, 0x00]);
}

#[test]
fn a_directory_in_place_of_the_file_is_unreadable() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::create_dir(&path).unwrap();
    assert!(matches!(
        read_license_file(&path),
        LicenseFile::Unreadable(_)
    ));
}

#[test]
fn moving_aside_renames_to_the_dated_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, "old").unwrap();
    let backup = move_aside(&path, 1_800_000_000).unwrap();
    assert_eq!(backup, dir.path().join("license.key.1800000000.bak"));
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "old");
    assert_eq!(read_license_file(&path), LicenseFile::Absent);
}

#[test]
fn moving_aside_refuses_an_existing_backup_name_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    let backup = dir.path().join("license.key.1800000000.bak");
    std::fs::write(&path, "current").unwrap();
    std::fs::write(&backup, "earlier").unwrap();
    let error = move_aside(&path, 1_800_000_000).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::AlreadyExists);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "current");
    assert_eq!(std::fs::read_to_string(&backup).unwrap(), "earlier");
}

#[test]
fn deleting_removes_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, "tessera.a.b").unwrap();
    delete_license_file(&path).unwrap();
    assert_eq!(read_license_file(&path), LicenseFile::Absent);
}
