// SPDX-License-Identifier: GPL-3.0-or-later
//! `PlatformDirs::config_file` follows the XDG layout on Linux, keeps the macOS
//! file under Application Support and reads Windows' legacy and native files.
//!
//! Every case builds the directories from values with `PlatformDirs::from_base`,
//! so no test reads or changes this process's environment.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use tessera_app::platform::{BaseDirs, PlatformDirs};
use tessera_app::{CONFIG_DIRECTORY, CONFIG_FILE, message_ids};
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::Platform;

fn base(home: &Path, config: &Path, data: &Path) -> BaseDirs {
    BaseDirs {
        home: home.to_path_buf(),
        config: config.to_path_buf(),
        data: data.to_path_buf(),
        state: None,
        runtime: None,
    }
}

/// Windows directories: `appdata` is the native base, `explicit` the `XDG_CONFIG_HOME` value.
fn windows_dirs(home: &Path, appdata: &Path, explicit: Option<&Path>) -> PlatformDirs {
    let explicit = explicit.map(|path| OsString::from(path.as_os_str()));
    PlatformDirs::from_base(
        Some(Platform::Windows),
        base(home, appdata, appdata),
        home.join(".config"),
        |name| {
            (name == "XDG_CONFIG_HOME")
                .then(|| explicit.clone())
                .flatten()
        },
    )
}

fn native_config(appdata: &Path) -> PathBuf {
    appdata.join("Tessera").join(CONFIG_FILE)
}

fn legacy_config(home: &Path) -> PathBuf {
    home.join(".config")
        .join(CONFIG_DIRECTORY)
        .join(CONFIG_FILE)
}

fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().expect("parent")).expect("create config dir");
    fs::write(path, contents).expect("write config");
}

#[test]
fn explicit_xdg_home_wins_over_legacy_and_appdata() {
    let root = tempfile::tempdir().expect("temporary config tree");
    let xdg = root.path().join("explicit");
    let home = root.path().join("home");
    let appdata = root.path().join("appdata");
    let selected = xdg.join(CONFIG_DIRECTORY).join(CONFIG_FILE);
    write(&selected, "window-max-count: 4\n");
    write(&legacy_config(&home), "window-max-count: 6\n");
    write(&native_config(&appdata), "window-max-count: 8\n");

    let dirs = windows_dirs(&home, &appdata, Some(&xdg));
    assert_eq!(dirs.config, xdg.join(CONFIG_DIRECTORY));
    assert_eq!(
        dirs.config_file().expect("explicit path resolves"),
        selected
    );
    assert_eq!(
        dirs.config_file().expect("explicit path resolves"),
        dirs.config.join(CONFIG_FILE)
    );
}

#[test]
fn legacy_only_config_is_selected_without_migration() {
    let root = tempfile::tempdir().expect("temporary config tree");
    let home = root.path().join("home");
    let appdata = root.path().join("appdata");
    let legacy = legacy_config(&home);
    write(&legacy, "window-max-count: 6\n");

    assert_eq!(
        windows_dirs(&home, &appdata, None)
            .config_file()
            .expect("legacy path resolves"),
        legacy
    );
    assert_eq!(
        fs::read_to_string(&legacy).expect("legacy remains"),
        "window-max-count: 6\n"
    );
    assert!(!native_config(&appdata).exists());
}

#[test]
fn legacy_and_native_collision_names_both_paths_and_does_not_save() {
    let root = tempfile::tempdir().expect("temporary config tree");
    let home = root.path().join("home");
    let appdata = root.path().join("appdata");
    let legacy = legacy_config(&home);
    let native = native_config(&appdata);
    write(&legacy, "window-max-count: 6\n");
    write(&native, "window-max-count: 8\n");

    let error = windows_dirs(&home, &appdata, None)
        .config_file()
        .expect_err("collision must stop selection and saving");
    assert_eq!(error.message_id(), message_ids::CONFIG_PATH_COLLISION);
    let rendered = error.to_string();
    assert!(
        rendered.contains(legacy.to_str().expect("legacy path")),
        "{rendered}"
    );
    assert!(
        rendered.contains(native.to_str().expect("native path")),
        "{rendered}"
    );
    assert_eq!(
        fs::read_to_string(&legacy).expect("legacy unchanged"),
        "window-max-count: 6\n"
    );
    assert_eq!(
        fs::read_to_string(&native).expect("native unchanged"),
        "window-max-count: 8\n"
    );
}

/// The collision error the resolution returns names both paths and tells the
/// user how to choose one, in every shipped locale.
#[test]
fn collision_diagnostic_names_both_paths_and_how_to_choose_in_every_locale() {
    let root = tempfile::tempdir().expect("temporary config tree");
    let home = root.path().join("home");
    let appdata = root.path().join("appdata");
    let legacy = legacy_config(&home);
    let native = native_config(&appdata);
    write(&legacy, "window-max-count: 6\n");
    write(&native, "window-max-count: 8\n");

    let error = windows_dirs(&home, &appdata, None)
        .config_file()
        .expect_err("both files exist");

    for locale in shipped_locales() {
        let rendered = error.render(&Localizer::with_locale(locale));
        assert!(
            rendered.contains(legacy.to_str().expect("legacy path")),
            "{locale}: {rendered}"
        );
        assert!(
            rendered.contains(native.to_str().expect("native path")),
            "{locale}: {rendered}"
        );
        assert!(
            rendered.contains("XDG_CONFIG_HOME"),
            "{locale}: rendered collision diagnostic must tell the user how to choose: {rendered}"
        );
    }
}

#[test]
fn appdata_resolves_without_legacy_file() {
    let root = tempfile::tempdir().expect("temporary config tree");
    let appdata = root.path().join("appdata");
    assert_eq!(
        windows_dirs(&root.path().join("home"), &appdata, None)
            .config_file()
            .expect("APPDATA resolves"),
        native_config(&appdata)
    );
}

#[test]
fn appdata_selection_loads_and_saves_only_native_config() {
    let root = tempfile::tempdir().expect("temporary config tree");
    let appdata = root.path().join("appdata");
    let home = root.path().join("home");
    let native = native_config(&appdata);
    let legacy = legacy_config(&home);
    write(&native, "window-max-count: 3\n");
    let native_before = fs::read(&native).expect("read selected config");

    let selected = windows_dirs(&home, &appdata, None)
        .config_file()
        .expect("APPDATA path resolves");
    assert_eq!(selected, native);

    let (mut config, _) = tessera_config::load_config(&selected).expect("load selected file");
    assert_eq!(config.window_max_count, 3);
    assert_eq!(
        fs::read(&selected).expect("read selected config"),
        native_before
    );
    let mut preferences = config.preferences().expect("decode preferences");
    preferences.window_resize_step = 11.0;
    config
        .set_preferences(&preferences)
        .expect("update preference");
    tessera_config::save_config(&selected, &config).expect("save selected file");

    let (saved, _) = tessera_config::load_config(&native).expect("read saved native file");
    assert_eq!(saved.window_max_count, 3);
    assert_eq!(saved.preferences().unwrap().window_resize_step, 11.0);
    assert!(!legacy.exists());
}

// No native folder and no legacy file is an explicit error, never a guessed path.
#[test]
fn missing_appdata_and_legacy_returns_explicit_error() {
    let root = tempfile::tempdir().expect("temporary config tree");
    let home = root.path().join("home");
    let dirs = PlatformDirs::from_base(
        Some(Platform::Windows),
        base(&home, Path::new(""), Path::new("")),
        home.join(".config"),
        |_| None,
    );
    assert_eq!(
        dirs.config_file()
            .expect_err("no AppData and no legacy file")
            .message_id(),
        message_ids::CONFIG_PATH_APPDATA
    );
}

#[test]
fn linux_resolves_under_the_config_base_without_creating_it() {
    let root = tempfile::tempdir().expect("temporary config tree");
    let config = root.path().join("custom_xdg");
    let dirs = PlatformDirs::from_base(
        Some(Platform::Linux),
        base(&root.path().join("home"), &config, &config),
        config.clone(),
        |_| None,
    );

    let resolved = dirs.config_file().expect("XDG path resolves");
    assert_eq!(dirs.config, config.join(CONFIG_DIRECTORY));
    assert_eq!(resolved, config.join(CONFIG_DIRECTORY).join(CONFIG_FILE));
    assert!(!config.exists());
}

#[test]
fn linux_returns_the_existing_configuration_file() {
    let root = tempfile::tempdir().expect("temporary config tree");
    let config = root.path().join("existing_config");
    let file = config.join(CONFIG_DIRECTORY).join(CONFIG_FILE);
    write(&file, "layouts:\n  - tall\n");
    let dirs = PlatformDirs::from_base(
        Some(Platform::Linux),
        base(&root.path().join("home"), &config, &config),
        config.clone(),
        |_| None,
    );

    let resolved = dirs.config_file().expect("XDG path resolves");
    assert_eq!(resolved, file);
    assert!(resolved.is_file());
}

// macOS keeps its configuration under Application Support: the XDG folder does not move it.
#[test]
fn macos_uses_application_support_not_the_xdg_folder() {
    let root = tempfile::tempdir().expect("temporary config tree");
    let home = root.path().join("macos_home");
    let xdg = root.path().join("macos_xdg");
    let support = home.join("Library/Application Support");
    let dirs = PlatformDirs::from_base(
        Some(Platform::MacOs),
        base(&home, &home.join("Library/Preferences"), &support),
        xdg,
        |_| None,
    );

    assert_eq!(
        dirs.config_file().expect("macOS path resolves"),
        support.join("Tessera").join(CONFIG_FILE)
    );
}
