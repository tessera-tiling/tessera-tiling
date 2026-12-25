// SPDX-License-Identifier: GPL-3.0-or-later
//! The configuration is `~/.config/tessera/tessera.yml` (or under an absolute
//! `XDG_CONFIG_HOME`) on every system, and the former folder is moved there once.
//!
//! Every case builds the directories from values with `PlatformDirs::from_base`,
//! so no test reads or changes this process's environment.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use rstest::rstest;
use tessera_app::platform::{BaseDirs, ConfigMigration, PlatformDirs, migrate_config_dir};
use tessera_app_test_support::assert_eq;
use tessera_ui::Platform;

/// The directories of `os` in a home at `root`, with `xdg` as `XDG_CONFIG_HOME`.
fn dirs(os: Platform, root: &Path, xdg: Option<OsString>) -> PlatformDirs {
    let home = root.join("home");
    let (config, data, state) = match os {
        Platform::MacOs => ("Library/Preferences", "Library/Application Support", None),
        Platform::Windows => ("AppData/Roaming", "AppData/Roaming", None),
        _ => (".config", ".local/share", Some(home.join(".local/state"))),
    };
    let local = home.join("AppData/Local").into_os_string();
    PlatformDirs::from_base(
        Some(os),
        BaseDirs {
            config: home.join(config),
            data: home.join(data),
            state,
            runtime: None,
            home,
        },
        |name| match name {
            "XDG_CONFIG_HOME" => xdg.clone(),
            "LOCALAPPDATA" => Some(local.clone()),
            _ => None,
        },
    )
}

/// A temporary folder named without a link on the way (macOS `/var`), which a move would
/// read as a dotfiles setup.
fn tree() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("temporary tree");
    let path = if cfg!(target_os = "macos") {
        dir.path().canonicalize().expect("canonical tree")
    } else {
        dir.path().to_path_buf()
    };
    (dir, path)
}

fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
    fs::write(path, contents).expect("write");
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

/// Moves the former folder of `dirs`, as a start does.
fn start(dirs: &PlatformDirs) -> std::io::Result<ConfigMigration> {
    match &dirs.former_config {
        Some(former) => migrate_config_dir(former, &dirs.config),
        None => Ok(ConfigMigration::NotNeeded),
    }
}

#[rstest]
fn a_new_file_is_in_dot_config_unless_xdg_config_home_is_absolute(
    #[values(Platform::Linux, Platform::MacOs, Platform::Windows)] os: Platform,
) {
    let (_dir, root) = tree();
    let dot_config = &root.join("home/.config/tessera/tessera.yml");
    let chosen = &root.join("chosen");
    for (xdg, file) in [
        (None, dot_config.clone()),
        (Some(OsString::new()), dot_config.clone()),
        (Some("relative/config".into()), dot_config.clone()),
        (
            Some(chosen.clone().into_os_string()),
            chosen.join("tessera/tessera.yml"),
        ),
    ] {
        assert_eq!(dirs(os, &root, xdg.clone()).config_file(), file, "{xdg:?}");
    }
    assert!(!&root.join("home").exists(), "naming creates nothing");
}

#[rstest]
fn a_file_in_both_places_uses_the_new_one_and_touches_neither(
    #[values(Platform::MacOs, Platform::Windows)] os: Platform,
) {
    let (_dir, root) = tree();
    let dirs = dirs(os, &root, None);
    let former = dirs.former_config.clone().expect("former folder");
    write(&dirs.config_file(), "new");
    write(&former.join("tessera.yml"), "former");
    write(&former.join("layouts/a.js"), "// a");

    assert_eq!(start(&dirs).expect("start"), ConfigMigration::KeptCurrent);

    assert_eq!(read(&dirs.config_file()), "new");
    assert_eq!(read(&former.join("tessera.yml")), "former");
    assert!(!dirs.config.join("layouts").exists());
}

/// The state, the licence and the locks stay where they are: only the
/// configuration and the custom layouts move.
#[rstest]
fn a_former_configuration_moves_once_and_leaves_every_other_file(
    #[values(Platform::MacOs, Platform::Windows)] os: Platform,
) {
    const STAYS: [&str; 11] = [
        "license.key",
        "seat.lock",
        "support.json",
        "sync/settings.json",
        "Run/control.sock",
        "instance.lock",
        "instance.pid",
        "monitor-arrangements.json",
        "update-check.json",
        "autostart-default",
        "sessions/work.yml",
    ];
    let (_dir, root) = tree();
    let dirs = dirs(os, &root, None);
    let former = dirs.former_config.clone().expect("former folder");
    write(&former.join("tessera.yml"), "kept");
    write(&former.join("layouts/a.js"), "// a");
    for name in STAYS {
        write(&former.join(name), name);
    }

    assert!(matches!(start(&dirs), Ok(ConfigMigration::Moved(_))));
    assert_eq!(
        start(&dirs).expect("second start"),
        ConfigMigration::NotNeeded
    );

    assert_eq!(read(&dirs.config_file()), "kept");
    assert_eq!(read(&dirs.config.join("layouts/a.js")), "// a");
    for name in STAYS {
        assert_eq!(read(&former.join(name)), name, "{name} stays");
        assert!(!dirs.config.join(name).exists(), "{name} is not copied");
    }
    assert!(!former.join("tessera.yml").exists());
    assert!(!former.join("layouts").exists());
}

#[rstest]
fn a_move_that_fails_is_an_error_and_deletes_nothing(
    #[values(Platform::MacOs, Platform::Windows)] os: Platform,
) {
    let (_dir, root) = tree();
    let dirs = dirs(os, &root, None);
    let former = dirs.former_config.clone().expect("former folder");
    write(&former.join("tessera.yml"), "kept");
    write(&former.join("layouts/a.js"), "// a");
    // A file where `~/.config` must be a folder.
    write(&root.join("home/.config"), "not a folder");

    assert!(start(&dirs).is_err());

    assert_eq!(read(&former.join("tessera.yml")), "kept");
    assert_eq!(read(&former.join("layouts/a.js")), "// a");
}

/// A dotfiles tool (stow, chezmoi) links the file: it stays a link to the same target,
/// a relative one too, and one into a file that does not move.
#[cfg(unix)]
#[rstest]
fn a_linked_file_stays_a_link(
    #[values("absolute", "../../../dotfiles/tessera.yml", "kept-here.yml")] link: &str,
) {
    let (_dir, root) = tree();
    let dirs = dirs(Platform::MacOs, &root, None);
    let former = dirs.former_config.clone().expect("former folder");
    fs::create_dir_all(&former).expect("former folder");
    let (link, target): (PathBuf, PathBuf) = match link {
        "kept-here.yml" => (link.into(), former.join(link)),
        "absolute" => {
            let target = root.join("home/dotfiles/tessera.yml");
            (target.clone(), target)
        }
        _ => (link.into(), root.join("home/dotfiles/tessera.yml")),
    };
    write(&target, "linked");
    std::os::unix::fs::symlink(&link, former.join("tessera.yml")).expect("link");

    assert!(matches!(start(&dirs), Ok(ConfigMigration::Moved(_))));

    assert!(dirs.config_file().is_symlink());
    assert_eq!(read(&dirs.config_file()), "linked");
    assert_eq!(read(&target), "linked");
}
