// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests: persistence.

mod comment_preservation;
mod config_compat;
mod config_paths;
mod diagnostic_ids_and_paths;
mod extension_keys;
mod list_comments;
mod main_pane;
mod malformed_layout;
mod mutation_guards;
mod persistence_edge_cases;
mod preserve_save_safety;
mod profile_errors;
mod profiles;
mod retired_layouts;
mod roundtrip_and_corrosion_resilience;
mod save_failures;
mod save_snapshot;
mod session_files;
mod yaml_roundtrip_and_unknown_keys;
mod yaml_spellings;

use std::path::PathBuf;

use tessera_config::persistence::SessionSave;
use tessera_config::{AppConfig, ConfigDiagnostic, ConfigOverrides, load_config};

/// A configuration file after a session saved its edits.
struct SavedFile {
    path: PathBuf,
    _directory: tempfile::TempDir,
}

impl SavedFile {
    fn text(&self) -> String {
        std::fs::read_to_string(&self.path).unwrap()
    }

    fn reloaded(&self) -> (AppConfig, Vec<ConfigDiagnostic>) {
        load_config(&self.path).unwrap()
    }
}

/// What a running session does to its configuration file: reads `text`, applies
/// `edit` to what it read, and saves it back as the session's own save does.
fn saved_by_a_session(text: &str, edit: impl FnOnce(&mut AppConfig)) -> SavedFile {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    std::fs::write(&path, text).unwrap();
    let (file_config, _) = load_config(&path).unwrap();
    let mut config = file_config.clone();
    edit(&mut config);
    SessionSave {
        path: &path,
        config: &config,
        file_config: &file_config,
        file_text: Some(text),
        overrides: &ConfigOverrides::default(),
        monitors: &[],
        floating_source: None,
        flush_directory: &|_| Ok(()),
    }
    .save()
    .unwrap();
    SavedFile {
        path,
        _directory: directory,
    }
}
