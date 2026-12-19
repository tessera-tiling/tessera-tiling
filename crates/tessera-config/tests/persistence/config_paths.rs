// SPDX-License-Identifier: GPL-3.0-or-later
//! Loading the native configuration file never falls through after selecting an invalid source.
use std::fs;

use tessera_config::{ConfigError, ConfigOverrides, load_native_config};

#[cfg(unix)]
use std::os::unix::fs::symlink;
use tessera_config::{AppConfig, save_config};

#[cfg(unix)]
#[test]
fn save_through_symlink_preserves_link_and_unknown_yaml_keys() {
    use tessera_config::load_config;

    let dir = tempfile::tempdir().unwrap();
    let actual = dir.path().join("actual.yml");
    let link = dir.path().join("config.yml");
    fs::write(&actual, "future-option: {nested: [kept, 7]}\n").unwrap();
    symlink(&actual, &link).unwrap();

    let (mut config, _) = load_config(&link).unwrap();
    config.window_margins = !config.window_margins;
    save_config(&link, &config).unwrap();

    assert!(
        fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    let (reloaded, _) = load_config(&link).unwrap();
    assert_eq!(reloaded, config);
    assert!(
        fs::read_to_string(&actual)
            .unwrap()
            .contains("future-option:")
    );
}

#[cfg(windows)]
#[test]
fn save_replaces_existing_file_contents_on_windows() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("config.yml");
    fs::write(&target, b"window-max-count: 123456789\n").unwrap();

    let config = AppConfig {
        window_max_count: 7,
        ..AppConfig::default()
    };
    save_config(&target, &config).unwrap();

    assert_eq!(fs::read(&target).unwrap(), b"window-max-count: 7\n");
}

#[test]
fn a_missing_native_file_is_the_defaults_with_the_overrides_applied() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join("tessera.yml");
    let overrides = ConfigOverrides {
        window_max_count: Some(9),
        ..Default::default()
    };

    let selected = load_native_config(&native, &overrides).unwrap();

    assert_eq!(selected.source, None);
    assert_eq!(selected.config.window_max_count, 9);
    assert!(!native.exists());
}

/// The folder of the native file always exists once the application has run
/// (it holds the instance lock on macOS); that is not a selected file.
#[test]
fn an_existing_folder_without_the_file_is_the_defaults_not_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join("tessera.yml");

    let selected = load_native_config(&native, &ConfigOverrides::default()).unwrap();

    assert_eq!(selected.source, None);
    assert_eq!(selected.config, AppConfig::default());
}

#[test]
fn the_native_file_is_selected_and_overridden_last() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join("tessera.yml");
    fs::write(&native, "window-max-count: 5\n").unwrap();

    let selected = load_native_config(&native, &ConfigOverrides::default()).unwrap();
    assert_eq!(selected.source, Some(native.clone()));
    assert_eq!(selected.config.window_max_count, 5);

    let overrides = ConfigOverrides {
        window_max_count: Some(9),
        ..Default::default()
    };
    let selected = load_native_config(&native, &overrides).unwrap();
    assert_eq!(selected.config.window_max_count, 9);
}

#[test]
fn an_invalid_native_file_is_an_error_and_never_the_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let native = dir.path().join("tessera.yml");
    fs::write(&native, "window-max-count: broken").unwrap();

    assert!(matches!(
        load_native_config(&native, &ConfigOverrides::default()),
        Err(ConfigError::Parse { path, .. }) if path == native
    ));
}
