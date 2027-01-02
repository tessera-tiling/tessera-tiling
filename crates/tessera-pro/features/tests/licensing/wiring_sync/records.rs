// SPDX-License-Identifier: Elastic-2.0
//! A pass needs the last merge and every unresolved choice.
use super::*;
use std::{collections::BTreeMap, fs};
use tessera_app_test_support::assert_eq;

const SCRIPT: &str = "layouts/grid.js";
const TEXT: &str = "export default 'grid';";

fn bytes(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(bytes(&path));
        } else {
            files.insert(path.clone(), fs::read(path).unwrap());
        }
    }
    files
}

#[test]
fn a_missing_record_starts_a_stable_snapshot() {
    let folder = tempfile::tempdir().unwrap();
    let mut desk = Machine::new(folder.path(), "desk", "");
    desk.write(SCRIPT, TEXT);
    let config = fs::read(&desk.config_file).unwrap();
    assert!(!base_file(&desk).exists());
    desk.tick();
    let record = fs::read(base_file(&desk)).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&record).unwrap();
    assert_eq!(saved["files"][SCRIPT], TEXT);
    let shared = bytes(folder.path());
    assert!(
        shared
            .iter()
            .any(|(path, data)| path.ends_with(SCRIPT) && data.as_slice() == TEXT.as_bytes())
    );

    desk.after(60);
    assert!(desk.page_error().is_none());
    assert_eq!(fs::read(base_file(&desk)).unwrap(), record);
    assert_eq!(fs::read(&desk.config_file).unwrap(), config);
    assert_eq!(fs::read(desk.file(SCRIPT)).unwrap(), TEXT.as_bytes());
    assert_eq!(bytes(folder.path()), shared);
}

#[rstest::rstest]
#[case::unreadable_base("base/snapshot.json", None)]
#[case::invalid_json("base/snapshot.json", Some(b"{".as_slice()))]
#[case::wrong_shape("base/snapshot.json", Some(b"{}".as_slice()))]
#[case::unreadable_choice("conflicts/theme.json", None)]
#[case::invalid_choice("conflicts/theme.json", Some(b"[".as_slice()))]
#[case::wrong_choice_shape("conflicts/theme.json", Some(b"{}".as_slice()))]
fn a_failed_read_keeps_the_records_and_both_folders(
    #[case] name: &str,
    #[case] broken: Option<&[u8]>,
) {
    let folder = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(folder.path());
    desk.edit("window-margin-size: 17\n");
    laptop.write(SCRIPT, TEXT);
    let state = sync_dir(laptop.state.path());
    let path = state.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    if let Some(data) = broken {
        fs::write(&path, data).unwrap();
    } else {
        if path.exists() {
            fs::remove_file(&path).unwrap();
        }
        fs::create_dir(&path).unwrap();
        fs::write(path.join("saved"), b"original").unwrap();
    }
    let mut records = bytes(&state);
    if let Some(data) = broken {
        records.insert(path.with_extension("invalid"), data.to_vec());
    }
    let config = fs::read(&laptop.config_file).unwrap();
    let shared = bytes(folder.path());

    laptop.after(60);
    if let Some(data) = broken {
        assert_eq!(fs::read(&path).unwrap(), data);
    }
    assert_eq!(fs::read(&laptop.config_file).unwrap(), config);
    assert_eq!(fs::read(laptop.file(SCRIPT)).unwrap(), TEXT.as_bytes());
    assert_eq!(bytes(folder.path()), shared);
    assert!(laptop.page_error().is_some());
    let report = laptop.app.sync_report();
    assert!(report["last_error"].is_string());
    assert!(report["conflicts"].is_null());
    assert_eq!(bytes(&state), records);
}

#[rstest::rstest]
fn a_failed_read_keeps_the_published_snapshot(#[values("manifest.json", "shared.yml")] name: &str) {
    let folder = tempfile::tempdir().unwrap();
    let mut desk = Machine::new(folder.path(), "desk", "");
    desk.tick();
    let path = snapshot(folder.path(), &desk).with_file_name(name);
    fs::remove_file(&path).unwrap();
    fs::create_dir(path).unwrap();
    desk.write(SCRIPT, TEXT);
    let record = fs::read(base_file(&desk)).unwrap();
    let config = fs::read(&desk.config_file).unwrap();
    let shared = bytes(folder.path());
    desk.after(60);
    assert_eq!(fs::read(base_file(&desk)).unwrap(), record);
    assert_eq!(fs::read(&desk.config_file).unwrap(), config);
    assert_eq!(fs::read(desk.file(SCRIPT)).unwrap(), TEXT.as_bytes());
    assert_eq!(bytes(folder.path()), shared);
    assert!(desk.page_error().is_some());
}

#[rstest::rstest]
fn a_part_of_the_own_manifest_is_published_again(#[values("", "{")] part: &str) {
    let folder = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(folder.path());
    let machine = id(&laptop);
    fs::write(snapshot(folder.path(), &laptop), part).unwrap();
    laptop.write(SCRIPT, TEXT);
    rounds(&mut [&mut laptop, &mut desk]);
    assert!(laptop.page_error().is_none());
    assert_eq!(id(&laptop), machine);
    assert_eq!(desk.text(SCRIPT).as_deref(), Some(TEXT));
}

/// The record is on this computer, so a removal in Tessera does not wait for the shared folder.
#[test]
fn a_removed_session_is_recorded_while_the_folder_cannot_be_read() {
    let folder = tempfile::tempdir().unwrap();
    let mut desk = Machine::new(folder.path(), "desk", "");
    for name in ["play", "work"] {
        desk.write(&format!("sessions/{name}.json"), &session(name, 1));
    }
    desk.tick();
    let manifest = snapshot(folder.path(), &desk);
    fs::remove_file(&manifest).unwrap();
    fs::create_dir(&manifest).unwrap();
    let sessions = desk.app.sessions_dir().unwrap().to_path_buf();
    desk.app
        .delete_window_session(&sessions, &SessionName::new("work").unwrap(), false)
        .unwrap();
    let record = fs::read(base_file(&desk)).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&record).unwrap();
    assert!(saved["files"]["sessions/play.json"].is_string());
    assert!(saved["files"]["sessions/work.json"].is_null());
    assert!(!saved["unsure"].to_string().contains("work"));
}
