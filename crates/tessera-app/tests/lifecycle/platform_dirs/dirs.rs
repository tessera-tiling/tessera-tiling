// SPDX-License-Identifier: GPL-3.0-or-later
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use tessera_app::platform::{BaseDirs, PlatformDirError, PlatformDirs};
use tessera_ui::Platform;

use super::tempdir;

fn base(home: &Path, config: &str, data: &str, xdg_extras: bool) -> BaseDirs {
    BaseDirs {
        home: home.to_path_buf(),
        config: home.join(config),
        data: home.join(data),
        state: xdg_extras.then(|| home.join(".local/state")),
        runtime: xdg_extras.then(|| PathBuf::from("/run/user/1000")),
    }
}

fn no_env(_: &str) -> Option<OsString> {
    None
}

#[test]
fn linux_keeps_the_xdg_folders() {
    let home = Path::new("/home/ana");
    // The list is split with the host's separator, and an entry is absolute only with a
    // drive on Windows.
    let root = if cfg!(windows) { "C:" } else { "" };
    let system = [
        PathBuf::from(format!("{root}/etc/xdg")),
        PathBuf::from(format!("{root}/opt/xdg")),
    ];
    let listed = std::env::join_paths(system.iter().cloned().chain([PathBuf::from("relative")]))
        .expect("no entry holds the separator");
    let dirs = PlatformDirs::from_base(
        Some(Platform::Linux),
        base(home, ".config", ".local/share", true),
        home.join(".config"),
        |name| (name == "XDG_CONFIG_DIRS").then(|| listed.clone()),
    );
    assert_eq!(dirs.config, home.join(".config/tessera"));
    assert_eq!(
        dirs.config_file().unwrap(),
        home.join(".config/tessera/tessera.yml")
    );
    assert_eq!(dirs.legacy_config, None);
    assert_eq!(dirs.config_home, home.join(".config"));
    assert_eq!(dirs.data_home, home.join(".local/share"));
    assert_eq!(dirs.system_config_dirs, system);
    assert_eq!(dirs.runtime_dir(), Ok(Path::new("/run/user/1000")));
    assert_eq!(
        dirs.sync_state_dir(),
        Ok(home.join(".local/state/tessera/sync"))
    );
    assert_eq!(
        dirs.sessions_dir(),
        Ok(home.join(".local/state/tessera/sessions"))
    );
    assert_eq!(
        dirs.log_file("tessera"),
        Some(home.join(".local/state/tessera/logs/tessera.log"))
    );
}

#[test]
fn linux_log_file_uses_xdg_state_home() {
    let home = Path::new("/home/ana");
    let mut native = base(home, ".config", ".local/share", true);
    native.state = Some(home.join("private"));
    let dirs = PlatformDirs::from_base(Some(Platform::Linux), native, home.join(".config"), no_env);
    assert_eq!(
        dirs.log_file("tessera"),
        Some(home.join("private/tessera/logs/tessera.log"))
    );
}

#[test]
fn linux_without_the_variable_uses_the_default_system_directory() {
    let home = Path::new("/home/ana");
    let dirs = PlatformDirs::from_base(
        Some(Platform::Linux),
        base(home, ".config", ".local/share", true),
        home.join(".config"),
        no_env,
    );
    assert_eq!(dirs.system_config_dirs, [PathBuf::from("/etc/xdg")]);
}

#[test]
fn macos_keeps_everything_under_application_support() {
    let home = Path::new("/Users/ada");
    let dirs = PlatformDirs::from_base(
        Some(Platform::MacOs),
        base(
            home,
            "Library/Preferences",
            "Library/Application Support",
            false,
        ),
        home.join(".config"),
        no_env,
    );
    let folder = home.join("Library/Application Support/Tessera");
    assert_eq!(dirs.config, folder);
    assert_eq!(dirs.config_file().unwrap(), folder.join("tessera.yml"));
    assert_eq!(dirs.legacy_config, Some(home.join(".config/tessera")));
    assert_eq!(dirs.instance_lock(), Ok(folder.join("instance.lock")));
    assert_eq!(dirs.sync_state_dir(), Ok(folder.join("sync")));
    assert_eq!(dirs.sessions_dir(), Ok(folder.join("sessions")));
    assert_eq!(
        dirs.log_file("tessera"),
        Some(home.join("Library/Logs/Tessera/tessera.log"))
    );
    assert_eq!(
        dirs.runtime_dir(),
        Err(PlatformDirError::Unsupported("runtime"))
    );
    assert!(dirs.system_config_dirs.is_empty());
}

#[test]
fn windows_keeps_its_roaming_folder_and_its_legacy_rule() {
    let root = tempdir();
    let home = root.path().join("home");
    let dirs = PlatformDirs::from_base(
        Some(Platform::Windows),
        base(&home, "AppData/Roaming", "AppData/Roaming", false),
        home.join(".config"),
        no_env,
    );
    let native = home.join("AppData/Roaming/Tessera/tessera.yml");
    assert_eq!(dirs.config_file().unwrap(), native);
    assert_eq!(dirs.legacy_config, None);
    assert_eq!(
        dirs.instance_lock(),
        Err(PlatformDirError::Unsupported("state"))
    );
    assert_eq!(
        dirs.sync_state_dir(),
        Err(PlatformDirError::Unsupported("state"))
    );
    assert_eq!(
        dirs.sessions_dir(),
        Err(PlatformDirError::Unsupported("state"))
    );
    assert_eq!(
        dirs.runtime_dir(),
        Err(PlatformDirError::Unsupported("runtime"))
    );
    assert_eq!(dirs.log_file("tessera"), None);

    // The file a previous version left under `~/.config` is read in place.
    let legacy = home.join(".config/tessera/tessera.yml");
    std::fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    std::fs::write(&legacy, "legacy").unwrap();
    assert_eq!(dirs.config_file().unwrap(), legacy);
}

#[test]
fn windows_names_the_control_port_folder_under_the_local_app_data() {
    let home = PathBuf::from("home");
    let local = |name: &str| (name == "LOCALAPPDATA").then(|| "C:/Users/u/AppData/Local".into());
    let dirs = PlatformDirs::from_base(
        Some(Platform::Windows),
        base(&home, "AppData/Roaming", "AppData/Roaming", false),
        home.join(".config"),
        local,
    );
    assert_eq!(
        dirs.runtime_dir(),
        Ok(Path::new("C:/Users/u/AppData/Local/Tessera/Run"))
    );
    assert_eq!(
        dirs.license_file(),
        Ok(PathBuf::from(
            "C:/Users/u/AppData/Local/Tessera/license.key"
        ))
    );
    assert_eq!(
        dirs.sync_state_dir(),
        Ok(PathBuf::from("C:/Users/u/AppData/Local/Tessera/sync"))
    );
}

#[cfg(target_os = "linux")]
#[test]
fn log_file_and_stderr_share_the_start_error() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempdir();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_tessera"))
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .env("TESSERA_LANG", "xx-test")
        .env("RUST_LOG", "debug")
        .env("HOME", home.path())
        .env("XDG_STATE_HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("XDG_RUNTIME_DIR", home.path())
        .arg("--autostart")
        .output()
        .unwrap();
    assert!(!output.status.success());
    let log = home.path().join("tessera/logs/tessera.log");
    assert!(
        log.exists(),
        "missing log, stderr {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(log.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    let text = std::fs::read_to_string(log).unwrap();
    assert!(
        text.lines()
            .any(|line| !line.is_empty() && String::from_utf8_lossy(&output.stderr).contains(line))
    );
}
