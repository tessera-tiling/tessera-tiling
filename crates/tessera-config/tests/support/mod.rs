// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared fixtures for the `tessera-config` integration tests: self-cleaning
//! temporary directories and a temporary config file. Each test binary
//! includes this module and uses only part of it.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use tessera_config::{AppConfig, ConfigDiagnostic, ConfigError, load_config};

/// The crate source directory at test runtime.
///
/// Nextest archive replay remaps the runtime `CARGO_MANIFEST_DIR` to the
/// guest checkout; a direct binary invocation falls back to the build-time
/// path.
pub fn crate_dir() -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf())
}

/// A fixture under `tests/fixtures/`.
pub fn fixture(name: &str) -> PathBuf {
    crate_dir().join("tests").join("fixtures").join(name)
}

/// A self-cleaning temporary directory; one per test.
pub struct TempDir {
    pub path: PathBuf,
    _dir: tempfile::TempDir,
}

impl TempDir {
    pub fn new(label: &str) -> Self {
        let dir = tempfile::Builder::new()
            .prefix(&format!("tessera-config-{label}-"))
            .tempdir()
            .expect("create temporary directory");
        Self {
            path: dir.path().to_path_buf(),
            _dir: dir,
        }
    }

    pub fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    /// File names currently in the directory, sorted for stable assertions.
    pub fn entries(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.path)
            .expect("list temporary directory")
            .map(|entry| entry.expect("read directory entry").file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

/// The configuration `yaml` decodes to, or why it does not.
pub fn load_text(yaml: &str) -> Result<AppConfig, ConfigError> {
    TempConfig::with(yaml).try_load().map(|(config, _)| config)
}

/// A `config.yml` in its own temporary directory; the directory lives as long
/// as the value (or its `dir` field).
pub struct TempConfig {
    pub dir: tempfile::TempDir,
    pub path: PathBuf,
}

impl TempConfig {
    /// A directory holding `config.yml` with `yaml` as its text.
    pub fn with(yaml: &str) -> Self {
        let dir = tempfile::tempdir().expect("temporary directory");
        let path = dir.path().join("config.yml");
        fs::write(&path, yaml).expect("write config");
        Self { dir, path }
    }

    pub fn try_load(&self) -> Result<(AppConfig, Vec<ConfigDiagnostic>), ConfigError> {
        load_config(&self.path)
    }

    pub fn load(&self) -> (AppConfig, Vec<ConfigDiagnostic>) {
        self.try_load().expect("load config")
    }

    pub fn write(&self, yaml: &str) {
        fs::write(&self.path, yaml).expect("write config");
    }

    pub fn read_bytes(&self) -> Vec<u8> {
        fs::read(&self.path).expect("read config bytes")
    }

    pub fn text(&self) -> String {
        fs::read_to_string(&self.path).expect("read config")
    }
}

/// True when the process can write despite directory permissions (root).
#[cfg(unix)]
pub fn can_write_ignoring_permissions(directory: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;

    let probe = directory.join(".permission-probe");
    let original = fs::metadata(directory)
        .expect("directory metadata")
        .permissions();
    fs::set_permissions(directory, fs::Permissions::from_mode(0o555))
        .expect("make probe directory read-only");
    let allowed = fs::write(&probe, b"probe").is_ok();
    fs::set_permissions(directory, original).expect("restore directory permissions");
    let _ = fs::remove_file(&probe);

    allowed
}
