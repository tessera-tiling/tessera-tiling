// SPDX-License-Identifier: GPL-3.0-or-later
//! Sessions over the fake backends of the support crate.

use tessera_app::wiring::App;
use tessera_backend::{BackendFactory, BackendRegistry};

use crate::ISOLATED_FACTORY;

pub fn scripted_session(path: std::path::PathBuf, factory: &'static dyn BackendFactory) -> App {
    let registry = BackendRegistry::new().register(factory);
    super::load_licensed(path, "en", &registry)
}

/// A session over the isolated fake, on a configuration file that lists `tall` and `extra_yaml`.
pub fn session_with_config(extra_yaml: &str) -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, format!("layouts:\n  - tall\n{extra_yaml}")).unwrap();
    (dir, scripted_session(path, &ISOLATED_FACTORY))
}

/// A session over the isolated fake on the configuration file at `path`.
pub fn isolated_session(path: std::path::PathBuf) -> App {
    scripted_session(path, &ISOLATED_FACTORY)
}
