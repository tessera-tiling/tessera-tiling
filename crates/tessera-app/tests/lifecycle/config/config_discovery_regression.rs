// SPDX-License-Identifier: GPL-3.0-or-later
//! Regression coverage for the configuration discovery precedence at the
//! application boundary.

use std::fs;
use std::path::{Path, PathBuf};

#[allow(unused_imports)]
use crate::config::common;

use tessera_app::wiring::App;
use tessera_backend::{BackendError, BackendFactory, BackendRegistry, Probe, SessionDriver};

/// A headless backend that reports an empty session.
struct HeadlessFactory;

impl BackendFactory for HeadlessFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> Probe {
        Probe::available(common::INTERACTIVE_WINDOW_OPERATIONS)
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(common::StaticDriver::new(
            || {
                common::snapshot_with(
                    tessera_core::geometry::Rect::new(0, 0, 1024, 768).expect("valid screen"),
                    None,
                    Vec::new(),
                    vec![tessera_core::WorkspaceId::new(0)],
                    Vec::new(),
                )
            },
            common::OneWorkspace::new([], None),
        )))
    }
}

fn registry() -> BackendRegistry {
    BackendRegistry::new().register(&HeadlessFactory)
}

/// The native path the application resolves from the XDG configuration home.
fn native_path(config_home: &Path) -> PathBuf {
    config_home.join("tessera").join("tessera.yml")
}

/// Writes a configuration file and returns its path.
fn write_config(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create configuration directory");
    }
    fs::write(path, contents).expect("write configuration file");
}

#[test]
fn the_session_uses_the_discovered_configuration_of_the_native_path() {
    let dir = tempfile::tempdir().expect("temporary configuration tree");
    let config_home = dir.path().join("xdg");
    let native = native_path(&config_home);

    write_config(&native, "window-max-count: 5\n");

    let registry = registry();
    let (session, _diagnostics) =
        App::load_with_registry(native.clone(), "en", &registry).expect("load the session");

    assert_eq!(session.config().window_max_count, 5);
}
