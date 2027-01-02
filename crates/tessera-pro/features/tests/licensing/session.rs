// SPDX-License-Identifier: Elastic-2.0
//! A session on a desktop without windows, with the sync folder on disk, the named presets and the
//! state of the Pro pages.

use std::collections::BTreeMap;
use std::path::Path;

use tessera_app::Extensions;
use tessera_app::wiring::{App, StartupEnv, SystemClock};
use tessera_app_test_support::extension::FakeLicense;
use tessera_app_test_support::harness::{Factory, pro};
use tessera_backend::BackendRegistry;
use tessera_core::sync::folder::{FileNames, SyncFolder, SyncFolderError};
use tessera_pro::access::{FeatureAccess, ProFeature};

thread_local! {
    /// Runs right after a snapshot of this test is in the folder, before the session goes on.
    pub static PUBLISHED: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
    /// Whether a computer whose sync opens now holds only the file names that Windows takes.
    pub static WINDOWS_NAMES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The sync folder on disk, which tells [`PUBLISHED`] of each publish, on a computer with these file
/// names.
struct WatchedFolder(Box<dyn SyncFolder>, FileNames);

fn watched_folder(folder: &Path, machine: &str) -> Option<Box<dyn SyncFolder>> {
    let folder = tessera_pro::sync_folder::open(folder, machine)?;
    let names = if WINDOWS_NAMES.get() {
        FileNames::Windows
    } else {
        folder.file_names()
    };
    Some(Box::new(WatchedFolder(folder, names)))
}

impl SyncFolder for WatchedFolder {
    fn machines(&self) -> Result<Vec<String>, SyncFolderError> {
        self.0.machines()
    }

    fn read(&self, machine: &str, path: &str) -> Result<Option<Vec<u8>>, SyncFolderError> {
        assert!(path == "manifest.json" || self.has_place(path), "{path}");
        self.0.read(machine, path)
    }

    fn file_names(&self) -> FileNames {
        self.1
    }

    fn is_one_place(
        &self,
        machine: &str,
        path: &str,
        other: &str,
    ) -> Result<bool, SyncFolderError> {
        self.0.is_one_place(machine, path, other)
    }

    fn publish(
        &self,
        files: &BTreeMap<String, Vec<u8>>,
        manifest: &[u8],
    ) -> Result<(), SyncFolderError> {
        assert!(files.keys().all(|path| self.has_place(path)), "{files:?}");
        self.0.publish(files, manifest)?;
        if let Some(then) = PUBLISHED.take() {
            then();
        }
        Ok(())
    }

    fn clean_stale(&self) -> Result<(), SyncFolderError> {
        self.0.clean_stale()
    }
}

/// The state a fake licence holds for `access`: its custom-layouts gate, for every feature.
pub fn uniform(access: &FeatureAccess) -> tessera_app::LicenseState {
    tessera_app::uniform_state(access.access(ProFeature::CustomLayouts).into())
}

/// As [`session_with_config`](tessera_app_test_support::harness::session::session_with_config), with a licence that grants Pro on every reload.
pub fn licensed_session_with_config(extra_yaml: &str) -> (tempfile::TempDir, App) {
    session_with_access(extra_yaml, pro())
}

/// A session whose licence gives `access` on every reload, whose sync folder
/// is the one on disk, which keeps its window sessions in `sessions/` beside the
/// configuration and which runs the named presets.
pub fn session_with_access(
    extra_yaml: &str,
    access: tessera_app::LicenseState,
) -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, format!("layouts:\n  - tall\n{extra_yaml}")).unwrap();
    let registry = BackendRegistry::new().register(Factory::without_windows());
    let (app, _) = App::load_with_registry_and_env(
        path,
        "en",
        &registry,
        Box::new(SystemClock),
        StartupEnv {
            sessions_dir: Some(dir.path().join("sessions")),
            extensions: Extensions::none()
                .with_sync_folder(watched_folder)
                .with_handler(tessera_pro::presets::PresetHandler)
                .with_sections(
                    &tessera_pro::preferences::SECTIONS,
                    tessera_pro::preferences::pages(),
                )
                .with_pages(tessera_pro::preferences::pages::ProPages)
                .with_license(FakeLicense(access)),
            ..StartupEnv::hermetic()
        },
    )
    .expect("fake backend session");
    (dir, app)
}
