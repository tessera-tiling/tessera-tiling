// SPDX-License-Identifier: Elastic-2.0
//! The `SyncFolder` port: the folder implementation and the fake answer alike,
//! plus what only the real folder can show (symlinks, temporary files).

use std::collections::BTreeMap;
use std::path::Path;

use tessera_app_test_support::{FakeSyncFolder, assert_eq};
use tessera_core::sync::folder::{MANIFEST_FILE, SyncFolder, SyncFolderError};
use tessera_core::sync::snapshot::{
    FILE_CAP, FORMAT, FileDigest, MANIFEST_CAP, MAX_FILES, MAX_GENERATION, Manifest, SHARED_CAP,
};
use tessera_pro::sync_folder::FolderSync;

const OWN: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "fedcba9876543210fedcba9876543210";

fn snapshot() -> BTreeMap<String, Vec<u8>> {
    BTreeMap::from([
        ("shared.yml".to_owned(), b"theme: dark\n".to_vec()),
        ("layouts/grid.js".to_owned(), b"export default 1;".to_vec()),
    ])
}

fn publishes_then_reads_back(folder: &impl SyncFolder) {
    folder.publish(&snapshot(), b"{}").unwrap();

    assert_eq!(folder.machines().unwrap(), vec![OWN.to_owned()]);
    assert_eq!(
        folder.read(OWN, "layouts/grid.js").unwrap(),
        Some(b"export default 1;".to_vec())
    );
    assert_eq!(
        folder.read(OWN, MANIFEST_FILE).unwrap(),
        Some(b"{}".to_vec())
    );
    assert_eq!(folder.read(OTHER, "shared.yml").unwrap(), None);
}

fn an_unsafe_path_keeps_the_previous_manifest(folder: &impl SyncFolder) {
    folder.publish(&snapshot(), b"first").unwrap();
    let mut files = snapshot();
    files.insert("../escape.yml".to_owned(), Vec::new());

    let refused = folder.publish(&files, b"second");

    assert_eq!(
        refused,
        Err(SyncFolderError::UnsafePath("../escape.yml".to_owned()))
    );
    assert_eq!(
        folder.read(OWN, MANIFEST_FILE).unwrap(),
        Some(b"first".to_vec())
    );
    assert!(matches!(
        folder.read(OWN, ".shared.yml.tessera-tmp"),
        Err(SyncFolderError::UnsafePath(_))
    ));
}

#[test]
fn the_folder_publishes_then_reads_back() {
    let dir = tempfile::tempdir().unwrap();
    publishes_then_reads_back(&FolderSync::new(dir.path(), OWN));
}

#[test]
fn the_fake_publishes_then_reads_back() {
    publishes_then_reads_back(&FakeSyncFolder::new(OWN));
}

#[test]
fn the_folder_keeps_the_previous_manifest_on_a_refused_path() {
    let dir = tempfile::tempdir().unwrap();
    an_unsafe_path_keeps_the_previous_manifest(&FolderSync::new(dir.path(), OWN));
}

#[test]
fn the_fake_keeps_the_previous_manifest_on_a_refused_path() {
    an_unsafe_path_keeps_the_previous_manifest(&FakeSyncFolder::new(OWN));
}

#[test]
fn the_fake_reads_what_another_machine_published() {
    let fake = FakeSyncFolder::new(OWN);
    fake.put(OTHER, "shared.yml", b"theme: light\n");

    assert_eq!(fake.machines().unwrap(), vec![OTHER.to_owned()]);
    assert_eq!(
        fake.read(OTHER, "shared.yml").unwrap(),
        Some(b"theme: light\n".to_vec())
    );
}

/// Linux keeps two names that differ only in upper and lower case; macOS and Windows keep one.
#[test]
fn the_folder_tells_whether_two_names_have_one_place() {
    let dir = tempfile::tempdir().unwrap();
    let folder = FolderSync::new(dir.path(), OWN);
    let [upper, lower] = ["layouts/Grid.js", "layouts/grid.js"];
    let files = [upper, lower].map(|name| (name.to_owned(), name.into()));
    folder.publish(&files.into(), b"{}").unwrap();

    let one_place = folder.is_one_place(OWN, upper, lower).unwrap();

    assert_eq!(one_place, cfg!(any(target_os = "macos", windows)));
    let read = folder.read(OWN, upper).unwrap().unwrap();
    assert_eq!(read, if one_place { lower } else { upper }.as_bytes());
}

/// `C:victim.js` is a file in the current folder of the drive, and `plain:victim.js` a part of `plain`.
#[cfg(windows)]
#[rstest::rstest]
#[case::drive("layouts/C:victim.js")]
#[case::drive_in_capitals("layouts/C:VICTIM.js")]
#[case::stream("layouts/plain:victim.js")]
#[case::device("layouts/con.js")]
fn a_name_that_windows_cannot_hold_is_refused_before_a_file_is_touched(#[case] name: &str) {
    let dir = tempfile::tempdir().unwrap();
    // `C:` names the current folder of that drive, so it must be the folder of this test.
    assert!(dir.path().starts_with(r"C:\"), "{dir:?}");
    std::env::set_current_dir(dir.path()).unwrap();
    std::fs::write("victim.js", b"mine").unwrap();
    let folder = FolderSync::new(dir.path(), OWN);
    folder.publish(&snapshot(), b"first").unwrap();
    let refused = || SyncFolderError::UnsafePath(name.to_owned());
    let mut files = snapshot();
    files.insert(name.to_owned(), b"theirs".to_vec());

    assert!(!folder.has_place(name));
    assert_eq!(folder.read(OWN, name), Err(refused()));
    assert_eq!(folder.publish(&files, b"second"), Err(refused()));

    assert_eq!(std::fs::read("victim.js").unwrap(), b"mine");
    let manifest = folder.read(OWN, MANIFEST_FILE).unwrap();
    assert_eq!(manifest, Some(b"first".to_vec()));
}

fn machine_dir(root: &Path, machine: &str) -> std::path::PathBuf {
    root.join("Tessera").join("machines").join(machine)
}

#[test]
fn stale_temporary_files_are_removed_from_this_machine_only() {
    let dir = tempfile::tempdir().unwrap();
    let folder = FolderSync::new(dir.path(), OWN);
    folder.publish(&snapshot(), b"{}").unwrap();
    let own_stale = machine_dir(dir.path(), OWN).join("layouts/.grid.js.tessera-tmp");
    std::fs::write(&own_stale, b"partial").unwrap();
    std::fs::create_dir_all(machine_dir(dir.path(), OTHER)).unwrap();
    let other_stale = machine_dir(dir.path(), OTHER).join(".shared.yml.tessera-tmp");
    std::fs::write(&other_stale, b"partial").unwrap();

    folder.clean_stale().unwrap();

    assert!(!own_stale.exists());
    assert!(other_stale.exists());
    assert!(machine_dir(dir.path(), OWN).join("shared.yml").exists());
}

#[cfg(unix)]
#[test]
fn a_symlink_inside_the_folder_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("shared.yml"), b"secret").unwrap();
    std::fs::create_dir_all(dir.path().join("Tessera/machines")).unwrap();
    std::os::unix::fs::symlink(outside.path(), machine_dir(dir.path(), OTHER)).unwrap();
    let folder = FolderSync::new(dir.path(), OWN);

    assert!(matches!(
        folder.read(OTHER, "shared.yml"),
        Err(SyncFolderError::Symlink(_))
    ));
    assert_eq!(folder.machines().unwrap(), Vec::<String>::new());
}

/// Each file is read up to its limit; one byte more is refused by name.
fn a_file_is_read_up_to_its_limit(folder: &impl SyncFolder) {
    for (path, cap) in [
        (MANIFEST_FILE, MANIFEST_CAP),
        ("shared.yml", SHARED_CAP),
        ("layouts/grid.js", FILE_CAP),
    ] {
        let publish = |bytes: &[u8]| {
            if path == MANIFEST_FILE {
                folder.publish(&BTreeMap::new(), bytes).unwrap();
            } else {
                let files = BTreeMap::from([(path.to_owned(), bytes.to_vec())]);
                folder.publish(&files, b"{}").unwrap();
            }
        };
        let mut bytes = vec![b' '; usize::try_from(cap).unwrap()];
        publish(&bytes);
        assert!(
            folder.read(OWN, path).unwrap() == Some(bytes.clone()),
            "{path}"
        );
        bytes.push(b' ');
        publish(&bytes);
        assert_eq!(
            folder.read(OWN, path).map(|bytes| bytes.map(|b| b.len())),
            Err(SyncFolderError::TooLarge {
                machine: OWN.to_owned(),
                path: path.to_owned(),
                cap,
            })
        );
    }
}

#[test]
fn the_folder_reads_a_file_up_to_its_limit() {
    let dir = tempfile::tempdir().unwrap();
    a_file_is_read_up_to_its_limit(&FolderSync::new(dir.path(), OWN));
}

#[test]
fn the_fake_reads_a_file_up_to_its_limit() {
    a_file_is_read_up_to_its_limit(&FakeSyncFolder::new(OWN));
}

/// A manifest far over every cap is refused, not read.
#[test]
fn a_file_over_every_cap_is_not_read_whole() {
    let dir = tempfile::tempdir().unwrap();
    let folder = FolderSync::new(dir.path(), OWN);
    std::fs::create_dir_all(machine_dir(dir.path(), OTHER)).unwrap();
    std::fs::File::create(machine_dir(dir.path(), OTHER).join(MANIFEST_FILE))
        .unwrap()
        .set_len(64 * 1024 * 1024)
        .unwrap();
    let read = folder.read(OTHER, MANIFEST_FILE);
    assert!(
        read.is_err(),
        "bytes returned: {:?}",
        read.map(|bytes| bytes.map(|b| b.len()))
    );
}

/// The largest number of files, with long names, each edited on ten machines.
#[test]
fn a_manifest_with_the_largest_number_of_files_is_read() {
    let paths: Vec<String> = (0..MAX_FILES)
        .map(|index| format!("layouts/{index:0>200}.js"))
        .collect();
    let clock: BTreeMap<String, u64> = (0..10)
        .map(|id| (format!("{id:032x}"), MAX_GENERATION))
        .collect();
    let manifest = Manifest {
        format: FORMAT,
        system: None,
        before_update: BTreeMap::new(),
        open: Vec::new(),
        unsure: Vec::new(),
        history: std::collections::BTreeMap::new(),
        included: std::collections::BTreeMap::new(),
        machine: OWN.to_owned(),
        label: "desk".to_owned(),
        generation: 1,
        base: clock.clone(),
        written_at_unix: 0,
        files: paths
            .iter()
            .map(|path| (path.clone(), FileDigest::of(b"")))
            .collect(),
        edits: Some(
            paths
                .into_iter()
                .map(|path| (path, clock.clone()))
                .collect(),
        ),
    };
    let dir = tempfile::tempdir().unwrap();
    let folder = FolderSync::new(dir.path(), OWN);
    folder
        .publish(
            &BTreeMap::new(),
            &serde_json::to_vec_pretty(&manifest).unwrap(),
        )
        .unwrap();

    let read = folder.read(OWN, MANIFEST_FILE).unwrap().unwrap();

    let read: Manifest = serde_json::from_slice(&read).unwrap();
    assert!(read == manifest);
    assert_eq!(
        read.verify(|_| Some(Vec::new()), |_| true, |_, _| false),
        Ok(Vec::new())
    );
}
fn backdate(path: &Path) -> std::time::SystemTime {
    let earlier = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(earlier)
        .unwrap();
    std::fs::metadata(path).unwrap().modified().unwrap()
}

#[test]
fn an_unchanged_file_keeps_its_time_of_change() {
    let dir = tempfile::tempdir().unwrap();
    let folder = FolderSync::new(dir.path(), OWN);
    let mut files = snapshot();
    folder.publish(&files, b"first").unwrap();
    let script = machine_dir(dir.path(), OWN).join("layouts/grid.js");
    let before = backdate(&script);

    files.insert("shared.yml".to_owned(), b"theme: light\n".to_vec());
    folder.publish(&files, b"second").unwrap();

    assert_eq!(
        std::fs::metadata(&script).unwrap().modified().unwrap(),
        before
    );
    assert_eq!(
        folder.read(OWN, "shared.yml").unwrap(),
        Some(b"theme: light\n".to_vec())
    );
    assert_eq!(
        folder.read(OWN, MANIFEST_FILE).unwrap(),
        Some(b"second".to_vec())
    );
}

#[test]
fn a_changed_file_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let folder = FolderSync::new(dir.path(), OWN);
    let mut files = snapshot();
    folder.publish(&files, b"first").unwrap();
    let script = machine_dir(dir.path(), OWN).join("layouts/grid.js");
    std::fs::write(&script, b"altered outside").unwrap();

    files.insert("shared.yml".to_owned(), b"theme: light\n".to_vec());
    folder.publish(&files, b"second").unwrap();

    assert_eq!(
        folder.read(OWN, "shared.yml").unwrap(),
        Some(b"theme: light\n".to_vec())
    );
    assert_eq!(
        folder.read(OWN, "layouts/grid.js").unwrap(),
        Some(b"export default 1;".to_vec())
    );
}

#[test]
fn a_name_that_differs_in_case_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let folder = FolderSync::new(dir.path(), OWN);
    let content = b"export default 1;".to_vec();
    let upper = BTreeMap::from([("layouts/Grid.js".to_owned(), content.clone())]);
    folder.publish(&upper, b"first").unwrap();

    let lower = BTreeMap::from([("layouts/grid.js".to_owned(), content.clone())]);
    folder.publish(&lower, b"second").unwrap();

    let layouts = machine_dir(dir.path(), OWN).join("layouts");
    let listed: Vec<_> = std::fs::read_dir(&layouts)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(
        listed.iter().any(|name| name == "grid.js"),
        "expected grid.js in {listed:?}"
    );
    assert_eq!(folder.read(OWN, "layouts/grid.js").unwrap(), Some(content));
}

#[test]
fn a_failed_write_keeps_the_previous_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let folder = FolderSync::new(dir.path(), OWN);
    folder.publish(&snapshot(), b"first").unwrap();
    let blocker = machine_dir(dir.path(), OWN).join("sessions");
    std::fs::write(&blocker, b"not a directory").unwrap();

    let mut files = snapshot();
    files.insert("sessions/work.json".to_owned(), b"{}".to_vec());
    let failed = folder.publish(&files, b"second");

    assert!(
        matches!(failed, Err(SyncFolderError::Io { .. })),
        "{failed:?}"
    );
    assert_eq!(
        folder.read(OWN, MANIFEST_FILE).unwrap(),
        Some(b"first".to_vec())
    );
}
