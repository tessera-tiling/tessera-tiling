// SPDX-License-Identifier: Elastic-2.0
//! A session over the isolated fake with the sync folder on disk, the named presets and the
//! state of the Pro pages.

use tessera_app::Extensions;
use tessera_app::wiring::{App, StartupEnv, SystemClock};
use tessera_app_test_support::ISOLATED_FACTORY;
use tessera_app_test_support::extension::FakeLicense;
use tessera_app_test_support::harness::pro;
use tessera_backend::BackendRegistry;
use tessera_pro::access::{FeatureAccess, ProFeature};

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
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let (app, _) = App::load_with_registry_and_env(
        path,
        "en",
        &registry,
        Box::new(SystemClock),
        StartupEnv {
            sessions_dir: Some(dir.path().join("sessions")),
            extensions: Extensions::none()
                .with_sync_folder(tessera_pro::sync_folder::open)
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
