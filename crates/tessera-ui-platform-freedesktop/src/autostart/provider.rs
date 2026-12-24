// SPDX-License-Identifier: GPL-3.0-or-later
//! The XDG autostart entry and the systemd user unit, enabled and disabled as one.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tessera_ui::autostart::{
    AutostartError, AutostartProvider, AutostartState, Plan, effective_state, plan_autostart,
};

use super::ServiceError;
use super::entry::{
    migrate_autostart_exec, read_owned_entry, remove_menu_entry_copy, render_autostart, set_hidden,
};
use super::systemd::{
    ServiceManager, ServiceVerb, Systemctl, UNIT, execute, is_autostart_enabled_with,
};
use crate::DesktopEntry;

/// The files the package ships, compiled in as the fallback.
#[derive(Clone, Debug)]
pub struct ShippedFiles {
    pub unit: Cow<'static, str>,
    pub autostart_entry_name: Cow<'static, str>,
    pub autostart_entry: Cow<'static, str>,
    pub menu_entry_name: Cow<'static, str>,
    pub menu_entry: Cow<'static, str>,
}

/// Where the unit, the executable and the shipped data live, and the system-wide
/// `XDG_CONFIG_DIRS` a disable must hide an entry of.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutostartPaths {
    pub unit: PathBuf,
    pub executable: PathBuf,
    pub data_dir: PathBuf,
    pub system_config_dirs: Vec<PathBuf>,
}

/// Reads the shipped copy of `name` from `data_dir`.
///
/// The copy installed by the package wins so a distribution that edits a
/// unit or an entry ships the edit; the copy compiled into the binary is the
/// fallback for a build tree, a `cargo install`, or a missing file, and keeps
/// the command working instead of failing on a partial installation.
pub(super) fn shipped_template(data_dir: &Path, name: &str, compiled: &str) -> String {
    std::fs::read_to_string(data_dir.join(name)).unwrap_or_else(|_| compiled.to_owned())
}

/// The autostart provider of freedesktop platforms: the XDG autostart entry
/// the session launches, plus the systemd user unit `tessera service` manages.
pub struct XdgSystemdAutostart<M = Systemctl> {
    paths: AutostartPaths,
    shipped: ShippedFiles,
    manager: M,
    /// Words a failure for the readback and the state, so the mechanism names no message catalog.
    describe: Arc<dyn Fn(&ServiceError) -> String + Send + Sync>,
}

impl<M: ServiceManager> XdgSystemdAutostart<M> {
    pub fn new(
        paths: AutostartPaths,
        shipped: ShippedFiles,
        manager: M,
        describe: Arc<dyn Fn(&ServiceError) -> String + Send + Sync>,
    ) -> Self {
        Self {
            paths,
            shipped,
            manager,
            describe,
        }
    }
}

impl<M: ServiceManager> XdgSystemdAutostart<M> {
    /// Enables or disables the entry and the unit, then reads the state back:
    /// `systemctl is-enabled` is the source of truth, and a request the
    /// manager accepted but did not apply is a [`AutostartError::VerificationFailed`],
    /// never a success.
    fn set_enabled_to(&self, enabled: bool) -> Result<AutostartState, AutostartError> {
        set_autostart_enabled(enabled, &self.paths, &self.shipped, &self.manager)
            .map_err(|error| AutostartError::IoFailure((self.describe)(&error)))?;
        let observed = is_autostart_enabled_with(&self.manager)
            .map_err(|error| AutostartError::IoFailure((self.describe)(&error)))?;
        if observed != enabled {
            return Err(AutostartError::VerificationFailed(format!(
                "{UNIT}: requested={}, is-enabled={}",
                state_word(enabled),
                state_word(observed),
            )));
        }
        Ok(if observed {
            AutostartState::Enabled
        } else {
            AutostartState::Disabled
        })
    }

    /// Whether the user's autostart entry exists and a session would skip it.
    fn entry_is_hidden(&self) -> bool {
        let Some(config_dir) = config_dir_of(&self.paths.unit) else {
            return false;
        };
        std::fs::read_to_string(
            config_dir
                .join("autostart")
                .join(self.shipped.autostart_entry_name.as_ref()),
        )
        .ok()
        .and_then(|contents| DesktopEntry::parse(&contents).ok())
        .is_some_and(|entry| !entry.autostart_enabled())
    }
}

impl<M: ServiceManager + Send + Sync> AutostartProvider for XdgSystemdAutostart<M> {
    fn state(&self) -> AutostartState {
        match is_autostart_enabled_with(&self.manager) {
            Ok(enabled) => effective_state(enabled, enabled && self.entry_is_hidden()),
            Err(error) => AutostartState::Unavailable {
                reason: AutostartError::IoFailure((self.describe)(&error)),
            },
        }
    }

    fn try_enable(&self) -> Result<AutostartState, AutostartError> {
        self.set_enabled_to(true)
    }

    fn try_disable(&self) -> Result<AutostartState, AutostartError> {
        self.set_enabled_to(false)
    }
}

/// The user's autostart entry as a toggle finds it.
struct UserEntry {
    /// The autostart directory the entry lives in.
    dir: PathBuf,
    /// The entry file.
    path: PathBuf,
    /// What Tessera writes for the configured executable.
    rendered: String,
    /// `None` means the entry is absent; `Some` keeps the current contents so a
    /// stale `Exec=` can be migrated and a failed toggle can restore them.
    current: Option<String>,
}

/// Safely enables or disables the XFCE autostart entry and systemd user unit.
///
/// The unit and the entry are toggled as one, each direction with its own
/// rollback: `enable_autostart` and `disable_autostart`.
pub fn set_autostart_enabled(
    enabled: bool,
    paths: &AutostartPaths,
    shipped: &ShippedFiles,
    manager: &impl ServiceManager,
) -> Result<(), ServiceError> {
    let unit = &paths.unit;
    if !unit.is_absolute() || unit.file_name().is_none_or(|name| name != UNIT) {
        return Err(ServiceError::Path(unit.clone()));
    }
    let config_dir = config_dir_of(unit).ok_or_else(|| ServiceError::Path(unit.clone()))?;
    let dir = config_dir.join("autostart");
    let path = dir.join(shipped.autostart_entry_name.as_ref());
    let rendered = render_autostart(shipped, &paths.data_dir, &paths.executable)?;
    let current = read_owned_entry(&path)?;
    let entry = UserEntry {
        dir,
        path,
        rendered,
        current,
    };
    if enabled {
        enable_autostart(paths, shipped, manager, &entry)
    } else {
        disable_autostart(paths, shipped, manager, &entry)
    }
}

/// Installs the entry and enables the unit, rolling both back on failure.
///
/// When enabling:
/// 1. Verifies if a unit already exists locally at `paths.unit` or in systemd's
///    search path (e.g. packaged unit). If neither exists, installs it atomically
///    using `paths.executable`. Preserves existing files without clobbering.
/// 2. Installs the XFCE desktop entry and enables the unit. XFCE launches the
///    application directly even if graphical-session.target is inactive. If the
///    target is active too, GApplication enforces a single instance. An entry
///    already owned by Tessera is not trusted byte for byte: an `Exec=` left by
///    a previous executable is migrated in place, and every other line — user
///    comments and custom keys included — is written back verbatim. An entry
///    that is not Tessera's is refused untouched.
/// 3. Removes an unmodified copy of the shipped application-menu entry
///    (`shipped.menu_entry_name`) from the autostart directory: the session would
///    start Tessera in preferences mode at every login, next to the controller
///    the autostart entry starts.
fn enable_autostart(
    paths: &AutostartPaths,
    shipped: &ShippedFiles,
    manager: &impl ServiceManager,
    entry: &UserEntry,
) -> Result<(), ServiceError> {
    // If neither the target path exists nor systemd already knows about this unit,
    // install the local user unit first.
    let unit_already_provided = paths.unit.exists() || manager.unit_exists(UNIT)?;
    if !unit_already_provided {
        execute(ServiceVerb::Install, paths, shipped, manager)?;
    }
    // The autostart directory holds one Tessera entry: the controller one.
    let menu_copy = remove_menu_entry_copy(shipped, &paths.data_dir, &entry.dir)?;
    let rewritten =
        plan_autostart(true, entry.current.as_deref(), false, &entry.rendered) != Plan::Leave;
    let written = if rewritten {
        let contents = match entry.current.as_deref() {
            Some(previous) => {
                set_hidden(&migrate_autostart_exec(previous, &entry.rendered)?, false)
            }
            None => entry.rendered.clone(),
        };
        write_atomically(&entry.path, &contents, entry.current.is_some())
    } else {
        Ok(())
    };
    // An entry this run did not write is not its own to take back.
    let undo_entry = rewritten && written.is_ok();
    if let Err(error) = written.and_then(|()| manager.run(&["enable", UNIT])) {
        // Best effort: the failure that stopped the enable is the one reported.
        if undo_entry {
            let _ = match entry.current.as_deref() {
                Some(previous) => write_atomically(&entry.path, previous, true),
                None => std::fs::remove_file(&entry.path).map_err(ServiceError::from),
            };
        }
        restore_menu_copy(shipped, &entry.dir, menu_copy.as_deref());
        return Err(error);
    }
    Ok(())
}

/// Disables the unit and removes the entry, rolling both back on failure.
///
/// When disabling:
/// Disables the unit and removes the managed desktop entry, preserving unit
/// files. Ownership is read from the entry's identity keys, so an entry written
/// for an executable that has since moved is still removable. An unmodified
/// copy of the application-menu entry is removed as well, so no Tessera entry is
/// left behind in the autostart directory.
fn disable_autostart(
    paths: &AutostartPaths,
    shipped: &ShippedFiles,
    manager: &impl ServiceManager,
    entry: &UserEntry,
) -> Result<(), ServiceError> {
    // Entries leave first: a failure here keeps the unit enabled and nothing is lost.
    let menu_copy = remove_menu_entry_copy(shipped, &paths.data_dir, &entry.dir)?;
    // Whether a system-wide entry survives the removal of the user's.
    let hide = paths
        .system_config_dirs
        .iter()
        .map(|dir| dir.join("autostart"))
        .any(|dir| dir != entry.dir && dir.join(shipped.autostart_entry_name.as_ref()).is_file());
    let left = match plan_autostart(false, entry.current.as_deref(), hide, &entry.rendered) {
        Plan::Hide => {
            let contents = set_hidden(entry.current.as_deref().unwrap_or(&entry.rendered), true);
            write_atomically(&entry.path, &contents, entry.current.is_some())
        }
        Plan::Remove => std::fs::remove_file(&entry.path).map_err(ServiceError::from),
        _ => Ok(()),
    };
    if let Err(error) = left {
        restore_menu_copy(shipped, &entry.dir, menu_copy.as_deref());
        return Err(error);
    }
    if let Err(error) = manager.run(&["disable", UNIT]) {
        match entry.current.as_deref() {
            Some(previous) => {
                let _ = write_atomically(&entry.path, previous, hide);
            }
            None if hide => {
                let _ = std::fs::remove_file(&entry.path);
            }
            None => {}
        }
        restore_menu_copy(shipped, &entry.dir, menu_copy.as_deref());
        return Err(error);
    }
    Ok(())
}

/// Puts a removed menu-entry copy back. Best effort, like every rollback step.
fn restore_menu_copy(shipped: &ShippedFiles, autostart_dir: &Path, menu_copy: Option<&str>) {
    if let Some(contents) = menu_copy {
        let _ = write_atomically(
            &autostart_dir.join(shipped.menu_entry_name.as_ref()),
            contents,
            false,
        );
    }
}

/// Writes `contents` to `path` atomically inside its own directory: the unit
/// and the autostart entry.
///
/// `overwrite` is false when the file does not exist yet, so a file created
/// between the check and the write is never clobbered. A path without a parent
/// directory is a bad path, not an I/O failure.
pub(super) fn write_atomically(
    path: &Path,
    contents: &str,
    overwrite: bool,
) -> Result<(), ServiceError> {
    crate::atomic_write::write_atomically(path, contents.as_bytes(), None, overwrite).map_err(
        |error| match error.kind() {
            std::io::ErrorKind::InvalidInput => ServiceError::Path(path.to_path_buf()),
            _ => error.into(),
        },
    )
}

/// `executable` as text a unit or an entry can launch: absolute, UTF-8, and
/// without a line break or NUL that would end the line it is written on.
pub(super) fn launchable(executable: &Path) -> Result<&str, ServiceError> {
    executable
        .to_str()
        .filter(|path| executable.is_absolute() && !path.contains(['\n', '\r', '\0']))
        .ok_or_else(|| ServiceError::Path(executable.to_path_buf()))
}

/// The `is-enabled` word for a requested or observed state, for the readback detail.
const fn state_word(enabled: bool) -> &'static str {
    if enabled { "enabled" } else { "disabled" }
}

/// The XDG config directory a `<config>/systemd/user/<unit>` path lives under.
fn config_dir_of(unit_path: &Path) -> Option<&Path> {
    unit_path.parent()?.parent()?.parent()
}
