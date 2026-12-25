// SPDX-License-Identifier: GPL-3.0-or-later
//! The per-user directories of the running platform: `etcetera`'s native base strategy
//! plus the rules it does not hold (the app folder, the configuration in `~/.config` on every
//! system, the log folder, the system configuration directories). The one
//! reader of the directory environment. A directory the platform does not have is a
//! typed `Unsupported`, never a guessed path.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use etcetera::base_strategy::{BaseStrategy, choose_native_strategy};
use tessera_ui::Platform;

use crate::{AppError, CONFIG_DIRECTORY, CONFIG_FILE, message_ids};

mod former;

pub use former::{ConfigMigration, layout_kept_in_both, migrate_config_dir};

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
    /// Where that folder was before (macOS and Windows: the native application folder).
    pub former_config: Option<PathBuf>,
    /// The base configuration directory (systemd user units, XDG autostart).
    pub config_home: PathBuf,
    /// The base data directory (the GNOME extension, the KWin script).
    pub data_home: PathBuf,
    /// The system-wide configuration directories (`XDG_CONFIG_DIRS`); Linux only.
    pub system_config_dirs: Vec<PathBuf>,
    state: Option<PathBuf>,
    runtime: Option<PathBuf>,
    logs: Option<PathBuf>,
}

impl PlatformDirs {
    /// The directories of `os` over its `native` base directories; `env` reads one variable.
    pub fn from_base(
        os: Option<Platform>,
        native: BaseDirs,
        env: impl Fn(&str) -> Option<OsString>,
    ) -> Self {
        // One rule on every system, so a person finds the file in one place.
        let config = env("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
            .unwrap_or_else(|| native.home.join(".config"))
            .join(CONFIG_DIRECTORY);
        let plain = || Self {
            os,
            home: native.home.clone(),
            config: config.clone(),
            former_config: None,
            config_home: native.config.clone(),
            data_home: native.data.clone(),
            system_config_dirs: Vec::new(),
            state: None,
            runtime: None,
            logs: None,
        };
        match os {
            // Preferences is for NSUserDefaults property lists; the state Tessera owns
            // lives under Application Support, next to the instance lock.
            Some(Platform::MacOs) => {
                let folder = native.data.join(NATIVE_FOLDER);
                Self {
                    former_config: Some(folder.clone()),
                    state: Some(folder.clone()),
                    logs: Some(native.home.join("Library/Logs").join(NATIVE_FOLDER)),
                    // Not `TMPDIR`: a shell can change it, and macOS removes old files there. Here
                    // the instance lock and the sockets it guards are always in one folder.
                    runtime: Some(folder.join("Run")),
                    ..plain()
                }
            }
            // The log lives in the local (non-roaming) application data folder, which only
            // `LOCALAPPDATA` names: a session without it keeps no log file, as a path is never guessed.
            Some(Platform::Windows) => {
                let local_app_data = env("LOCALAPPDATA")
                    .filter(|dir| !dir.is_empty())
                    .map(PathBuf::from);
                Self {
                    // No `%APPDATA%`, no former folder: a path is never guessed.
                    former_config: native
                        .config
                        .is_absolute()
                        .then(|| native.config.join(NATIVE_FOLDER)),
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
                    ..plain()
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
                ..plain()
            },
        }
    }

    /// The directories of this process.
    pub fn from_process() -> Result<Self, AppError> {
        let no_home = |_| AppError::new(message_ids::CONFIG_PATH);
        let native = choose_native_strategy().map_err(no_home)?;
        Ok(Self::from_base(
            super::running_platform(),
            BaseDirs::of(&native),
            |name| std::env::var_os(name),
        ))
    }

    /// The configuration file: the current one, else the one still in the former folder, which
    /// only a start of the desktop program moves.
    pub fn config_file(&self) -> PathBuf {
        let current = self.config.join(CONFIG_FILE);
        if current.symlink_metadata().is_ok() {
            return current;
        }
        self.former_config
            .as_ref()
            .map(|dir| dir.join(CONFIG_FILE))
            .filter(|file| file.symlink_metadata().is_ok())
            .unwrap_or(current)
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
