// SPDX-License-Identifier: GPL-3.0-or-later
//! A save that cannot be edited in place fails, and the file stays as it is.
//!
//! The canonical rendering of the configuration drops the comments, the order
//! and the line endings of the file, so a save that cannot edit the file in
//! place must fail rather than write the canonical rendering over it. The
//! file is left byte-identical, CRLF line endings included.

use std::fs;
use std::path::Path;

use tessera_config::{AppConfig, ConfigError, load_config, save_config};

/// A file whose alias sits inside a sequence: changing the value the alias
/// points at changes the meaning of the sequence, which cannot be edited in
/// place.
pub(super) fn file_with_an_alias_in_a_sequence(line_ending: &str) -> String {
    ["window-max-count: &n 8", "future: [*n]", ""].join(line_ending)
}

/// The configuration of the file, with its count changed.
fn changed_config(path: &Path) -> AppConfig {
    let mut config = load_config(path).expect("the file loads").0;
    config.window_max_count = 9;
    config
}

pub(super) fn save_that_cannot_be_edited_in_place(path: &Path) -> ConfigError {
    save_config(path, &changed_config(path)).expect_err("the save must fail")
}

#[test]
fn a_save_that_cannot_be_edited_in_place_fails_and_leaves_the_file_as_it_is() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let before = file_with_an_alias_in_a_sequence("\n");
    fs::write(&path, &before).unwrap();

    let error = save_that_cannot_be_edited_in_place(&path);

    assert!(
        matches!(error, ConfigError::NotEditableInPlace),
        "expected a not-editable refusal, got {error:?}"
    );
    assert_eq!(
        error.message_id().as_str(),
        "error-config-save-not-editable"
    );
    assert_eq!(
        fs::read(&path).expect("re-read the file"),
        before.as_bytes(),
        "the file must stay byte-identical"
    );
}
