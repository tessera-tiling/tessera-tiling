// SPDX-License-Identifier: GPL-3.0-or-later
//! Loading of the configuration file the application resolved.
//!
//! The application owns the path: it names the per-platform file (XDG on Linux,
//! Application Support on macOS, the roaming application data folder on Windows)
//! and hands it here. This crate neither resolves a directory nor looks anywhere
//! else, and it never migrates a user's file.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::{AppConfig, ConfigDiagnostic, ConfigError, ConfigOverrides, load_config};

/// Selected source and its decoded configuration. No file means built-in
/// defaults; explicit overrides are still applied last.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigSelection {
    pub source: Option<PathBuf>,
    pub config: AppConfig,
    pub diagnostics: Vec<ConfigDiagnostic>,
}

/// Loads `native_path` when it exists, otherwise built-in defaults. No files are
/// written. A broken file never falls through to defaults.
pub fn load_native_config(
    native_path: &Path,
    overrides: &ConfigOverrides,
) -> Result<ConfigSelection, ConfigError> {
    let exists = match fs::metadata(native_path) {
        Ok(_) => true,
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(source) => {
            return Err(ConfigError::Read {
                path: native_path.to_path_buf(),
                source,
            });
        }
    };
    let source = exists.then(|| native_path.to_path_buf());
    let (mut config, diagnostics) = match &source {
        Some(path) => load_config(path)?,
        None => (AppConfig::default(), Vec::new()),
    };
    config.apply_overrides(overrides);
    Ok(ConfigSelection {
        source,
        config,
        diagnostics,
    })
}
