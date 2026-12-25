// SPDX-License-Identifier: GPL-3.0-or-later
//! The per-user directories of the running platform: `etcetera`'s native base strategy
//! plus the rules it does not hold (the app folder, the configuration under Application
//! Support on macOS, the log folder, the system configuration directories). The one
//! reader of the directory environment. A directory the platform does not have is a
//! typed `Unsupported`, never a guessed path.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use etcetera::base_strategy::{BaseStrategy, Xdg, choose_native_strategy};
use tessera_ui::Platform;

use crate::{AppError, CONFIG_DIRECTORY, CONFIG_FILE, message_ids};

mod legacy;
mod windows;

pub use legacy::{ConfigMigration, migrate_config_dir};
use windows::windows_config_path_from;

/// The app folder under the native base directories of macOS and Windows.
const NATIVE_FOLDER: &str = "Tessera";

/// The base directories a strategy answers, as plain paths.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BaseDirs {
    pub home: PathBuf,
    pub config: PathBuf,
    pub data: PathBuf,
    pub state: Option<PathBuf>,
    pub runtime: Option<PathBuf>,
}

impl BaseDirs {
    /// The answers of `strategy`.
    pub fn of(strategy: &impl BaseStrategy) -> Self {
        Self {
            home: strategy.home_dir().to_path_buf(),
            config: strategy.config_dir(),
            data: strategy.data_dir(),
            state: strategy.state_dir(),
            runtime: strategy.runtime_dir(),
        }
    }
}

/// Why a directory cannot be named.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PlatformDirError {
    /// The platform has no such directory.
    #[error("no {0} directory on this platform")]
    Unsupported(&'static str),
}

/// The per-user directories of the running platform, decided once from values.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlatformDirs {
    os: Option<Platform>,
    /// The user's home directory.
    pub home: PathBuf,
    /// The folder that holds `tessera.yml` and the custom layouts.
    pub config: PathBuf,
    /// Where that folder was before the native one (macOS: the XDG folder).
    pub legacy_config: Option<PathBuf>,
    /// The base configuration directory (systemd user units, XDG autostart).
    pub config_home: PathBuf,
    /// The base data directory (the GNOME extension, the KWin script).
    pub data_home: PathBuf,
    /// The system-wide configuration directories (`XDG_CONFIG_DIRS`); Linux only.
    pub system_config_dirs: Vec<PathBuf>,
    explicit_config_home: Option<OsString>,
    state: Option<PathBuf>,
    runtime: Option<PathBuf>,
    logs: Option<PathBuf>,
}

impl PlatformDirs {
    /// The directories of `os` over its `native` base directories. `xdg_config` is the
    /// XDG configuration directory, where macOS kept its folder; `env` reads one variable.
    pub fn from_base(
        os: Option<Platform>,
        native: BaseDirs,
        xdg_config: PathBuf,
        env: impl Fn(&str) -> Option<OsString>,
    ) -> Self {
        let plain = |config: PathBuf| Self {
            os,
            home: native.home.clone(),
            config,
            legacy_config: None,
            config_home: native.config.clone(),
            data_home: native.data.clone(),
            system_config_dirs: Vec::new(),
            explicit_config_home: None,
            state: None,
            runtime: None,
            logs: None,
        };
        match os {
            // Preferences is for NSUserDefaults property lists; the files Tessera owns
            // live under Application Support, next to the instance lock.
            Some(Platform::MacOs) => {
                let folder = native.data.join(NATIVE_FOLDER);
                Self {
                    legacy_config: Some(xdg_config.join(CONFIG_DIRECTORY)),
                    state: Some(folder.clone()),
                    logs: Some(native.home.join("Library/Logs").join(NATIVE_FOLDER)),
                    // Not `TMPDIR`: a shell can change it, and macOS removes old files there. Here
                    // the instance lock and the sockets it guards are always in one folder.
                    runtime: Some(folder.join("Run")),
                    ..plain(folder)
                }
            }
            // The log lives in the local (non-roaming) application data folder, which only
            // `LOCALAPPDATA` names: a session without it keeps no log file, as a path is never guessed.
            Some(Platform::Windows) => {
                let explicit_config_home = env("XDG_CONFIG_HOME");
                let local_app_data = env("LOCALAPPDATA")
                    .filter(|dir| !dir.is_empty())
                    .map(PathBuf::from);
                let config = explicit_config_home
                    .as_deref()
                    .filter(|path| !path.is_empty())
                    .map(PathBuf::from)
                    .filter(|path| path.is_absolute())
                    .map(|dir| dir.join(CONFIG_DIRECTORY))
                    .unwrap_or_else(|| native.config.join(NATIVE_FOLDER));
                Self {
                    explicit_config_home,
                    // The licence key, sync state and window sessions belong to this device:
                    // local, never roaming.
                    state: local_app_data.clone().map(|dir| dir.join(NATIVE_FOLDER)),
                    logs: local_app_data
                        .clone()
                        .map(|dir| dir.join(NATIVE_FOLDER).join("Logs")),
                    // The control port's file lives in the per-user local folder: Windows has no
                    // runtime directory, and without one `tessera service restart` and
                    // `tessera do` cannot reach the running instance.
                    runtime: local_app_data.map(|dir| dir.join(NATIVE_FOLDER).join("Run")),
                    ..plain(config)
                }
            }
            // `Platform` is `#[non_exhaustive]`: Linux and any platform without its own
            // arm follow XDG.
            _ => Self {
                system_config_dirs: system_config_dirs(env("XDG_CONFIG_DIRS")),
                state: native.state.as_ref().map(|dir| dir.join(CONFIG_DIRECTORY)),
                logs: native
                    .state
                    .as_ref()
                    .map(|dir| dir.join(CONFIG_DIRECTORY).join("logs")),
                runtime: native.runtime.clone(),
                ..plain(native.config.join(CONFIG_DIRECTORY))
            },
        }
    }

    /// The directories of this process.
    pub fn from_process() -> Result<Self, AppError> {
        let no_home = |_| AppError::new(message_ids::CONFIG_PATH);
        let native = choose_native_strategy().map_err(no_home)?;
        let xdg = Xdg::new().map_err(no_home)?;
        Ok(Self::from_base(
            super::running_platform(),
            BaseDirs::of(&native),
            xdg.config_dir(),
            |name| std::env::var_os(name),
        ))
    }

    /// The configuration file. Windows keeps reading a file a previous version left
    /// under `~/.config`, and refuses when that one and the native one both exist.
    pub fn config_file(&self) -> Result<PathBuf, AppError> {
        if self.os == Some(Platform::Windows) {
            return windows_config_path_from(
                self.explicit_config_home.as_deref(),
                Some(self.home.as_os_str()),
                Some(self.config_home.as_os_str()),
            );
        }
        Ok(self.config.join(CONFIG_FILE))
    }

    /// The single-instance lock file, where the platform keeps state files.
    pub fn instance_lock(&self) -> Result<PathBuf, PlatformDirError> {
        self.state
            .as_ref()
            .map(|dir| dir.join("instance.lock"))
            .ok_or(PlatformDirError::Unsupported("state"))
    }

    /// The licence key file, where the platform keeps state files.
    pub fn license_file(&self) -> Result<PathBuf, PlatformDirError> {
        self.state
            .as_ref()
            .map(|dir| dir.join("license.key"))
            .ok_or(PlatformDirError::Unsupported("state"))
    }

    /// The local folder-sync state (`settings.json`, `machine-id`, `base/`,
    /// `conflicts/`). It lives apart from the configuration and is never synced.
    pub fn sync_state_dir(&self) -> Result<PathBuf, PlatformDirError> {
        self.state
            .as_ref()
            .map(|dir| dir.join("sync"))
            .ok_or(PlatformDirError::Unsupported("state"))
    }
    pub fn monitor_arrangements(&self) -> Option<PathBuf> {
        self.state
            .as_ref()
            .map(|dir| dir.join("monitor-arrangements.json"))
    }
    pub fn first_frames(&self) -> Option<PathBuf> {
        self.state.as_ref().map(|dir| dir.join("first-frames.json"))
    }
    /// Local release check history and the last announced version.
    pub fn update_state(&self) -> Option<PathBuf> {
        self.state.as_ref().map(|dir| dir.join("update-check.json"))
    }

    /// The settings of the file that were not used and that the user was told of.
    pub fn told_settings(&self) -> Option<PathBuf> {
        self.state
            .as_ref()
            .map(|dir| dir.join("told-settings.json"))
    }

    /// The folder of saved window sessions, one file per session, beside the state file.
    pub fn sessions_dir(&self) -> Result<PathBuf, PlatformDirError> {
        self.state
            .as_ref()
            .map(|dir| dir.join("sessions"))
            .ok_or(PlatformDirError::Unsupported("state"))
    }

    /// The per-user runtime directory, where the platform has one.
    pub fn runtime_dir(&self) -> Result<&Path, PlatformDirError> {
        self.runtime
            .as_deref()
            .ok_or(PlatformDirError::Unsupported("runtime"))
    }

    /// The log file `name`; `None` where the platform keeps no log file.
    pub fn log_file(&self, name: &str) -> Option<PathBuf> {
        self.logs
            .as_ref()
            .map(|dir| dir.join(format!("{name}.log")))
    }
}

/// `XDG_CONFIG_DIRS`: the absolute entries, or `/etc/xdg` when it names none.
fn system_config_dirs(value: Option<OsString>) -> Vec<PathBuf> {
    let listed: Vec<PathBuf> = value
        .as_deref()
        .map(std::env::split_paths)
        .into_iter()
        .flatten()
        .filter(|dir| dir.is_absolute())
        .collect();
    if listed.is_empty() {
        vec![PathBuf::from("/etc/xdg")]
    } else {
        listed
    }
}

/// Whether this process may use the folders of the person. Off by default, so a test program
/// that reaches [`dirs`] gets an error and never reads or writes the person's own files.
static SESSION_FOLDERS: AtomicBool = AtomicBool::new(false);

/// Lets this process use the folders its environment names. The entry of the shipped
/// executables calls it first; a test calls it only where its environment is made for it.
pub fn use_session_folders() {
    SESSION_FOLDERS.store(true, Ordering::SeqCst);
}

/// The directories of this process, read once; an error before [`use_session_folders`].
pub fn dirs() -> Result<&'static PlatformDirs, AppError> {
    static DIRS: OnceLock<Result<PlatformDirs, AppError>> = OnceLock::new();
    if !SESSION_FOLDERS.load(Ordering::SeqCst) {
        return Err(AppError::with_detail(
            message_ids::CONFIG_PATH,
            "use_session_folders was not called",
        ));
    }
    DIRS.get_or_init(PlatformDirs::from_process)
        .as_ref()
        .map_err(Clone::clone)
}
