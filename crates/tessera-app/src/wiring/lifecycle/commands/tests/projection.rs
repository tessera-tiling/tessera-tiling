// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::Arc;

use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::{Factory, Shared};

use crate::wiring::{App, BackendRegistry, Input, ProjectionCause};

#[test]
fn projection_is_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(
        &config,
        "layouts:\n  - tall\n  - wide\nwindow-margins: true\n",
    )
    .unwrap();
    let shared = Arc::new(Shared::default());
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&shared))));
    let registry = BackendRegistry::new().register(factory);
    let (mut session, _) = App::load_with_registry(config.clone(), "en", &registry).unwrap();
    session.handle(Input::Start).result.unwrap();
    session.project(ProjectionCause::PreferenceChange).unwrap();
    shared.take();
    let saved = std::fs::read_to_string(&config).unwrap();
    let modified = std::fs::metadata(&config).unwrap().modified().unwrap();

    session.project(ProjectionCause::PreferenceChange).unwrap();

    assert_eq!(shared.take(), Vec::<String>::new());
    assert_eq!(std::fs::read_to_string(&config).unwrap(), saved);
    assert_eq!(
        std::fs::metadata(&config).unwrap().modified().unwrap(),
        modified
    );
}
