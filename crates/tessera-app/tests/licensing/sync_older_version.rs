// SPDX-License-Identifier: GPL-3.0-or-later
//! A snapshot of an older version does not hold the settings that version keeps local. Its
//! silence about them is not a removal.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use rstest::rstest;
use tessera_app::Extensions;
use tessera_app::wiring::{App, Input, StartupEnv};
use tessera_app_test_support::{FakeSyncFolder, ISOLATED_FACTORY, assert_eq};
use tessera_backend::BackendRegistry;
use tessera_backend_test_support::FakeClock;
use tessera_config::sync_state::{SyncSettings, SyncState};
use tessera_core::sync::folder::{FileNames, MANIFEST_FILE, SyncFolder, SyncFolderError};
use tessera_core::sync::snapshot::{FileDigest, Manifest, SHARED_FILE};

const OLDER: &str = "0123456789abcdef0123456789abcdef";
/// The settings the older version does not know as shared, with values that are not defaults.
const UNKNOWN_TO_IT: [&str; 3] = [
    "layout-suggestions: false",
    "centered-max-width-percent: 75",
    "adaptive-column-min-width-mm: 400",
];

/// The folder both the session and the test hold.
struct Held(Rc<FakeSyncFolder>);

impl SyncFolder for Held {
    fn machines(&self) -> Result<Vec<String>, SyncFolderError> {
        self.0.machines()
    }

    fn read(&self, machine: &str, path: &str) -> Result<Option<Vec<u8>>, SyncFolderError> {
        self.0.read(machine, path)
    }

    fn file_names(&self) -> FileNames {
        self.0.file_names()
    }

    fn is_one_place(&self, _: &str, _: &str, _: &str) -> Result<bool, SyncFolderError> {
        Ok(false)
    }

    fn publish(
        &self,
        files: &BTreeMap<String, Vec<u8>>,
        manifest: &[u8],
    ) -> Result<(), SyncFolderError> {
        self.0.publish(files, manifest)
    }

    fn clean_stale(&self) -> Result<(), SyncFolderError> {
        self.0.clean_stale()
    }
}

#[rstest]
#[case::without_edits_after_it_read_this_one(true, false)]
#[case::without_edits_before_it_read_this_one(false, false)]
#[case::with_edits_after_it_read_this_one(true, true)]
fn settings_an_older_version_does_not_sync_keep_their_values(
    #[case] it_read_this_one: bool,
    #[case] it_writes_edits: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(
        &config,
        format!(
            "layouts:\n  - tall\ntheme: light\n{}\n",
            UNKNOWN_TO_IT.join("\n")
        ),
    )
    .unwrap();
    let state = SyncState::open(&dir.path().join("sync")).unwrap();
    let own = state.machine_id(|| Ok([0xab; 16])).unwrap();
    state
        .save_settings(&SyncSettings {
            folder: Some(dir.path().to_path_buf()),
            machine_label: "updated".to_owned(),
            enabled: true,
        })
        .unwrap();
    let folder = Rc::new(FakeSyncFolder::new(&own));
    let shared_folder = Rc::clone(&folder);
    let clock = FakeClock::new();
    let (mut app, _) = App::load_with_registry_and_env(
        config.clone(),
        "en",
        &BackendRegistry::new().register(&ISOLATED_FACTORY),
        Box::new(clock.clone()),
        StartupEnv {
            extensions: Extensions::none()
                .with_sync_folder(move |_, _| Some(Box::new(Held(Rc::clone(&shared_folder))))),
            ..StartupEnv::hermetic()
        },
    )
    .expect("the session loads");
    app.with_feature_access(tessera_app::uniform_state(
        tessera_app::FeatureGate::Available,
    ));
    app.open_sync(Some(dir.path().join("sync")));
    app.handle(Input::Tick).result.unwrap();

    let published = folder.read(&own, MANIFEST_FILE).unwrap().unwrap();
    let mut manifest: Manifest = serde_json::from_slice(&published).unwrap();
    let shared = folder.read(&own, SHARED_FILE).unwrap().unwrap();
    let shared = String::from_utf8(shared).unwrap();
    let known: String = shared
        .lines()
        .filter(|line| !UNKNOWN_TO_IT.contains(line))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(
        shared.lines().count() - known.lines().count(),
        UNKNOWN_TO_IT.len(),
        "this version shares the three: {shared}"
    );
    let theirs = known.replace("theme: light", "theme: dark");
    let mut edits = manifest.edits.take().unwrap();
    for line in UNKNOWN_TO_IT {
        edits.remove(line.split_once(':').unwrap().0);
    }
    edits
        .get_mut("theme")
        .unwrap()
        .insert(OLDER.to_owned(), manifest.generation + 1);
    let older = Manifest {
        format: 1,
        machine: OLDER.to_owned(),
        label: "older".to_owned(),
        generation: manifest.generation + 1,
        base: if it_read_this_one {
            BTreeMap::from([(own.clone(), manifest.generation)])
        } else {
            BTreeMap::new()
        },
        files: BTreeMap::from([(SHARED_FILE.to_owned(), FileDigest::of(theirs.as_bytes()))]),
        edits: it_writes_edits.then_some(edits),
        ..manifest
    };
    let before = std::fs::read_to_string(&config).unwrap();
    folder.put(OLDER, SHARED_FILE, theirs.as_bytes());
    folder.put(OLDER, MANIFEST_FILE, &serde_json::to_vec(&older).unwrap());

    clock.advance(Duration::from_secs(60));
    app.handle(Input::Tick).result.unwrap();

    let report = app.sync_report();
    assert!(report["last_import"].is_null());
    assert_eq!(report["conflicts"], serde_json::json!([]));
    assert_eq!(report["machines"][0]["format"], 1);
    let text = std::fs::read_to_string(&config).unwrap();
    assert_eq!(text, before);
    let lost: Vec<_> = UNKNOWN_TO_IT
        .into_iter()
        .filter(|line| !text.contains(line))
        .collect();
    assert_eq!(lost, [""; 0], "{text}");
}
