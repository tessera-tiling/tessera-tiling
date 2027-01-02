// SPDX-License-Identifier: GPL-3.0-or-later
//! `save_with` writes from the text the caller observed, and refuses to
//! write when the file moved after that observation.

use std::fs;
use std::path::Path;

use tessera_config::persistence::{SAVE_ATTEMPTS, SaveRequest, SessionSave, save_with};
use tessera_config::{AppConfig, ConfigError, ConfigOverrides};

fn config_with(window_max_count: u32) -> AppConfig {
    AppConfig {
        window_max_count,
        ..AppConfig::default()
    }
}

/// An edit that lands between the snapshot and the write is reported with the
/// documented kind and nothing is written: the file keeps the other writer's
/// bytes.
#[test]
fn a_file_edited_after_the_snapshot_is_refused_and_left_as_it_is() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let snapshot = "window-max-count: 8\n";
    fs::write(&path, snapshot).unwrap();
    let edited = "window-max-count: 8\nmy-own-key: kept\n";
    fs::write(&path, edited).unwrap();

    let request = SaveRequest::new(Some(snapshot), &|_| Ok(()));
    let error = save_with(&path, &config_with(9), &request).expect_err("the snapshot is stale");

    match error {
        ConfigError::ChangedDuringSave { ref path } => {
            assert_eq!(path, &directory.path().join("tessera.yml"))
        }
        other => panic!("expected ConfigError::ChangedDuringSave, got {other:?}"),
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);
    assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
}

/// A file created after the snapshot said there was none is refused too.
#[test]
fn a_file_created_after_an_absent_snapshot_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    fs::write(&path, "my-own-key: kept\n").unwrap();

    let request = SaveRequest::new(None, &|_| Ok(()));
    let error = save_with(&path, &config_with(9), &request).expect_err("the snapshot is stale");

    assert!(matches!(error, ConfigError::ChangedDuringSave { .. }));
    assert_eq!(fs::read_to_string(&path).unwrap(), "my-own-key: kept\n");
}

/// An extension that is in the snapshot is carried over: the write edits the
/// text it was given, not a second read.
#[test]
fn an_extension_in_the_snapshot_is_not_dropped() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let snapshot = "window-max-count: 8\nmy-own-key: kept\n";
    fs::write(&path, snapshot).unwrap();
    let mut config = tessera_config::persistence::decode_config(snapshot, &path)
        .unwrap()
        .0;
    config.window_max_count = 9;

    let request = SaveRequest::new(Some(snapshot), &|_| Ok(()));
    let saved = save_with(&path, &config, &request).unwrap();

    assert!(saved.contains("my-own-key: kept"), "{saved}");
    assert!(saved.contains("window-max-count: 9"), "{saved}");
    assert_eq!(fs::read_to_string(&path).unwrap(), saved);
}

fn session<'a>(
    path: &'a Path,
    config: &'a AppConfig,
    file_config: &'a AppConfig,
    file_text: &'a str,
    overrides: &'a ConfigOverrides,
) -> SessionSave<'a> {
    SessionSave {
        path,
        config,
        file_config,
        file_text: Some(file_text),
        overrides,
        monitors: &[],
        floating_source: None,
        flush_directory: &|_| Ok(()),
    }
}

#[test]
fn save_retries_merge_then_keeps_an_extension_added_before_the_write() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let text = "window-max-count: 8\n";
    fs::write(&path, text).unwrap();

    let mut edits = 0;
    let saved = session(
        &path,
        &config_with(9),
        &AppConfig::default(),
        text,
        &ConfigOverrides::default(),
    )
    .save_observing(|| {
        if edits == 0 {
            fs::write(&path, "window-max-count: 8\nmy-own-key: kept\n").unwrap();
        }
        edits += 1;
    })
    .unwrap();

    assert_eq!(edits, 2, "the save merges again after the file moved");
    assert!(saved.unsynced.is_none());
    assert_eq!(saved.text, fs::read_to_string(&path).unwrap());
    assert!(saved.text.contains("my-own-key: kept"), "{}", saved.text);
    assert!(saved.text.contains("window-max-count: 9"), "{}", saved.text);
}

#[test]
fn save_reports_changed_during_save_after_its_attempts_without_overwriting() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let text = "window-max-count: 8\n";
    fs::write(&path, text).unwrap();

    let mut edits = 0;
    let error = session(
        &path,
        &config_with(9),
        &AppConfig::default(),
        text,
        &ConfigOverrides::default(),
    )
    .save_observing(|| {
        edits += 1;
        fs::write(&path, format!("my-own-key: v{edits}\n")).unwrap();
    })
    .err()
    .expect("the save must give up");

    assert!(matches!(error, ConfigError::ChangedDuringSave { .. }));
    assert_eq!(edits, SAVE_ATTEMPTS);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        format!("my-own-key: v{edits}\n")
    );
}

#[test]
fn a_failed_directory_flush_is_a_complete_save_with_a_warning() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let text = "window-max-count: 8\n";
    fs::write(&path, text).unwrap();
    let config = config_with(9);
    let file_config = AppConfig::default();
    let overrides = ConfigOverrides::default();
    let mut save = session(&path, &config, &file_config, text, &overrides);
    save.flush_directory = &|_| Err(std::io::Error::other("fsync failed"));

    let saved = save.save().unwrap();

    assert!(matches!(
        saved.unsynced,
        Some(ConfigError::SavedUnsynced { .. })
    ));
    assert_eq!(saved.text, fs::read_to_string(&path).unwrap());
    assert!(saved.text.contains("window-max-count: 9"));
}

#[test]
fn profile_save_refuses_another_computers_write_in_the_same_minute() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let snapshot = "profiles: []\n";
    let other = "profiles: [{name: remote, when: {outputs: {count-at-least: 1}}}]\n";
    fs::write(&path, snapshot).unwrap();
    let decode = |text| {
        tessera_config::persistence::decode_config(text, &path)
            .unwrap()
            .0
    };
    let file = decode(snapshot);
    let edited = decode("profiles: [{name: desk, when: {outputs: {count-at-least: 1}}}]\n");
    let result = session(&path, &edited, &file, snapshot, &ConfigOverrides::default())
        .save_observing(|| fs::write(&path, other).unwrap());
    assert_eq!(fs::read_to_string(&path).unwrap(), other);
    assert!(matches!(result, Err(ConfigError::ChangedDuringSave { .. })));
}

#[test]
fn profiles_sequence_comments_survive_a_priority_change() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let text = "profiles:\n  - name: desk\n    priority: 10 # only here\n    when: {outputs: {count-at-least: 1}}\n";
    fs::write(&path, text).unwrap();
    let edited = tessera_config::persistence::decode_config(&text.replace("10", "20"), &path)
        .unwrap()
        .0;
    assert!(
        tessera_config::save_config(&path, &edited)
            .unwrap()
            .contains("# only here")
    );
}
