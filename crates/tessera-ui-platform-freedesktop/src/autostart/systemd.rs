// SPDX-License-Identifier: GPL-3.0-or-later
//! The systemd user unit: `systemctl --user` behind the [`ServiceManager`]
//! seam, the unit Tessera renders, and the `tessera service` verbs.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use super::ServiceError;
use super::provider::{AutostartPaths, ShippedFiles, launchable, write_atomically};
use tessera_ui::autostart::{AUTOSTART_ARG, SERVICE_MANAGER_CALL_TIMEOUT, is_controller_command};

pub const UNIT: &str = "tessera.service";

/// A verb `tessera service` runs against the unit; its word is the `systemctl` verb.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServiceVerb {
    Install,
    Uninstall,
    Start,
    Stop,
    Enable,
    Disable,
    Reload,
    Restart,
}

impl ServiceVerb {
    /// The command-line word, which is also the `systemctl` verb and the
    /// technical identifier the JSON output reports for this verb.
    ///
    /// It matches the word the command line accepts, so a machine reader never
    /// has to map a second vocabulary onto the command it asked for.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::Uninstall => "uninstall",
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Enable => "enable",
            Self::Disable => "disable",
            Self::Reload => "reload",
            Self::Restart => "restart",
        }
    }
}

/// The raw answers of `systemctl`, as `tessera service status --json` prints them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnitStatus {
    pub installed: bool,
    pub enabled: String,
    pub active: String,
}
/// The recognized states returned by `systemctl is-active`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SystemdUnitState {
    Active,
    Failed,
    Inactive,
    Activating,
    Deactivating,
}

/// Maps `systemctl is-active` output to its systemd state.
#[must_use]
pub fn unit_state(word: &str) -> Option<SystemdUnitState> {
    match word {
        "active" | "reloading" | "refreshing" => Some(SystemdUnitState::Active),
        "failed" => Some(SystemdUnitState::Failed),
        "inactive" => Some(SystemdUnitState::Inactive),
        "activating" => Some(SystemdUnitState::Activating),
        "deactivating" | "maintenance" => Some(SystemdUnitState::Deactivating),
        _ => None,
    }
}

/// Injection boundary: tests never contact the user's service manager.
pub trait ServiceManager {
    fn run(&self, arguments: &[&str]) -> Result<(), ServiceError>;
    fn query(&self, arguments: &[&str]) -> Result<String, ServiceError>;
    fn unit_exists(&self, unit: &str) -> Result<bool, ServiceError> {
        let output = self.query(&["show", unit, "-p", "FragmentPath", "--value"])?;
        Ok(!output.trim().is_empty())
    }
}

pub struct Systemctl;

/// `systemctl --user <arguments>`, not yet run.
fn systemctl(arguments: &[&str]) -> Command {
    let mut command = Command::new("systemctl");
    command.arg("--user").args(arguments);
    command
}

/// Runs `command` with piped output; a child that outlives `bound` is killed and
/// reported as [`ServiceError::Timeout`].
fn output_within(mut command: Command, bound: Duration) -> Result<Output, ServiceError> {
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let pid = child.id();
    let (sender, receiver) = mpsc::channel();
    // The thread owns the child, so it is also the one that reaps it after a kill.
    thread::spawn(move || {
        let _ = sender.send(child.wait_with_output());
    });
    match receiver.recv_timeout(bound) {
        Ok(output) => Ok(output?),
        Err(RecvTimeoutError::Timeout) => {
            // shortcut: std cannot kill a child another thread waits on, so use kill(1)
            // on its pid; replace with a pidfd/Child handle when the wait moves off-thread.
            let _ = Command::new("kill")
                .args(["-KILL", &pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            // Wait for the wait_with_output thread to reap the killed child so
            // callers never observe a still-living or zombie pid after Timeout.
            let _ = receiver.recv_timeout(Duration::from_secs(2));
            Err(ServiceError::Timeout)
        }
        Err(RecvTimeoutError::Disconnected) => {
            Err(std::io::Error::other("systemctl wait thread ended").into())
        }
    }
}

impl ServiceManager for Systemctl {
    fn run(&self, arguments: &[&str]) -> Result<(), ServiceError> {
        let output = output_within(systemctl(arguments), SERVICE_MANAGER_CALL_TIMEOUT)?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stderr = stderr.trim();
        Err(if stderr.is_empty() {
            ServiceError::ExitStatus(output.status.code())
        } else {
            ServiceError::Detail(stderr.to_owned())
        })
    }

    fn query(&self, arguments: &[&str]) -> Result<String, ServiceError> {
        let output = output_within(systemctl(arguments), SERVICE_MANAGER_CALL_TIMEOUT)?;
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !stdout.is_empty() {
            // Commands like `is-enabled` print a recognized state keyword on stdout
            // even when exiting with non-zero exit code (e.g. 1 for "disabled", 4 for "not-found").
            Ok(stdout)
        } else if output.status.success() {
            Ok(String::new())
        } else {
            // Empty stdout on failure means an operational/connection failure, e.g.
            // cannot connect to dbus / user scope bus.
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            if !stderr.is_empty() {
                Err(ServiceError::Detail(stderr))
            } else {
                Err(ServiceError::ExitStatus(output.status.code()))
            }
        }
    }
}

/// Lets a provider borrow its manager, so a caller can still inspect it.
impl<M: ServiceManager + ?Sized> ServiceManager for &M {
    fn run(&self, arguments: &[&str]) -> Result<(), ServiceError> {
        (**self).run(arguments)
    }

    fn query(&self, arguments: &[&str]) -> Result<String, ServiceError> {
        (**self).query(arguments)
    }

    fn unit_exists(&self, unit: &str) -> Result<bool, ServiceError> {
        (**self).unit_exists(unit)
    }
}

/// The user unit a `<config_home>/systemd/user` directory holds, not the XDG search path.
///
/// Creates nothing: the directory is made by the install that writes the unit.
pub fn user_unit_path(config_home: &Path) -> PathBuf {
    config_home.join("systemd/user").join(UNIT)
}

/// Renders a unit for the actual installed executable, preserving spaces and
/// escaping systemd's percent/dollar expansion. Never interpolates a shell.
///
/// The template is the unit in `data_dir`, else the package's copy beside
/// `executable`, else the one the build ships.
pub fn render_unit(
    shipped: &ShippedFiles,
    data_dir: &Path,
    executable: &Path,
) -> Result<String, ServiceError> {
    let template = std::fs::read_to_string(data_dir.join(UNIT))
        .ok()
        .or_else(|| packaged_unit(executable))
        .unwrap_or_else(|| shipped.unit.to_string());
    let executable = launchable(executable)?;
    let escaped = executable
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
        .replace('$', "$$");
    let replacement = format!("ExecStart=\"{escaped}\" {AUTOSTART_ARG}");
    let mut section = "";
    let mut rewritten = false;
    let mut rendered = String::with_capacity(template.len());
    for line in template.split_inclusive('\n') {
        let content = line.strip_suffix('\n').unwrap_or(line);
        let trimmed = content.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = &trimmed[1..trimmed.len() - 1];
        }
        if section == "Service"
            && !rewritten
            && let Some(value) = trimmed.strip_prefix("ExecStart=")
            && is_controller_command(value)
        {
            let indent = content.len() - content.trim_start().len();
            let end = content.trim_end().len();
            rendered.push_str(&content[..indent]);
            rendered.push_str(&replacement);
            rendered.push_str(&content[end..]);
            rewritten = true;
        } else {
            rendered.push_str(content);
        }
        if line.ends_with('\n') {
            rendered.push('\n');
        }
    }
    Ok(rendered)
}

/// The unit a package installed beside `executable`: `<prefix>/lib/systemd/user`
/// for `<prefix>/bin/tessera`. No recipe installs `<prefix>/share/tessera`, so
/// this is where a distribution's edit of the unit is found.
fn packaged_unit(executable: &Path) -> Option<String> {
    let prefix = executable.parent()?.parent()?;
    std::fs::read_to_string(prefix.join("lib/systemd/user").join(UNIT)).ok()
}

/// Whether `contents` is a user unit that starts the Tessera controller.
///
/// The unit may have been written for an executable that has since moved, so
/// ownership is read from `[Service] ExecStart=` rather than compared byte by
/// byte with the current render.
fn is_managed_unit(contents: &str) -> bool {
    let mut section = "";
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = &trimmed[1..trimmed.len() - 1];
        } else if section == "Service"
            && let Some(value) = trimmed.strip_prefix("ExecStart=")
        {
            return is_controller_command(value);
        }
    }
    false
}

/// Installs/removes only the explicit Tessera unit. Installation does not start,
/// enable, or alter autostart entries; uninstall does not stop a running daemon.
/// Uninstall recognizes a unit by the controller it launches, so a unit written
/// for an executable that has since moved is still removable; a unit Tessera
/// does not own is refused untouched.
pub fn execute(
    verb: ServiceVerb,
    paths: &AutostartPaths,
    shipped: &ShippedFiles,
    manager: &impl ServiceManager,
) -> Result<(), ServiceError> {
    let path = &paths.unit;
    if !path.is_absolute() || path.file_name().is_none_or(|name| name != UNIT) {
        return Err(ServiceError::Path(path.clone()));
    }
    match verb {
        ServiceVerb::Install => {
            // A unit Tessera wrote (any ExecStart of the controller) is replaced so a
            // package upgrade refreshes it; anything else is an administrator's and is refused.
            let overwrite = match std::fs::symlink_metadata(path) {
                Ok(metadata) if metadata.is_file() => {
                    let contents = std::fs::read_to_string(path)?;
                    if !is_managed_unit(&contents) {
                        return Err(ServiceError::Path(path.clone()));
                    }
                    true
                }
                Ok(_) => return Err(ServiceError::Path(path.clone())),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
                Err(error) => return Err(error.into()),
            };
            let unit = render_unit(shipped, &paths.data_dir, &paths.executable)?;
            write_atomically(path, &unit, overwrite)?;
            manager.run(&["daemon-reload"])
        }
        ServiceVerb::Uninstall => {
            let metadata = std::fs::symlink_metadata(path)?;
            if !metadata.is_file() {
                return Err(ServiceError::Path(path.clone()));
            }
            let contents = std::fs::read_to_string(path)?;
            // The installed unit may have been written for an executable that
            // has since moved, so ownership comes from what it launches.
            if !is_managed_unit(&contents) {
                return Err(ServiceError::Path(path.clone()));
            }
            if let Ok(status) = manager.query(&["is-enabled", UNIT])
                && is_enabled_state(status.trim())
            {
                manager.run(&["disable", UNIT])?;
            }
            std::fs::remove_file(path)?;
            manager.run(&["daemon-reload"])
        }
        // `systemctl` takes the command-line word. The unit declares
        // `ExecReload=/bin/kill -HUP $MAINPID`, so a reload reaches the
        // controller as SIGHUP and the running configuration is re-read in place.
        other => manager.run(&[other.word(), UNIT]),
    }
}

/// The unit's observed state. Every state, a stopped or failed unit included, is an
/// answer; only a manager that cannot be queried is an error.
pub fn unit_status(manager: &impl ServiceManager) -> Result<UnitStatus, ServiceError> {
    Ok(UnitStatus {
        installed: manager.unit_exists(UNIT)?,
        enabled: manager.query(&["is-enabled", UNIT])?.trim().to_owned(),
        active: manager.query(&["is-active", UNIT])?.trim().to_owned(),
    })
}

/// Checks whether the user service is enabled via systemd --user.
///
/// States follow the `is-enabled` table of systemctl(1)
/// (<https://www.freedesktop.org/software/systemd/man/latest/systemctl.html#is-enabled%20UNIT%E2%80%A6>):
/// only `enabled` and `enabled-runtime` mean the unit starts at login. `linked` and
/// `linked-runtime` (a symlink to a unit outside the search path) exit non-zero there,
/// so they are not enabled. `bad` is documented as never printed, so it stays an error.
///
/// Returns `Ok(false)` for every other documented non-enabled state.
/// Propagates `Err(ServiceError)` if systemctl query fails (e.g. systemd connection error).
pub fn is_autostart_enabled_with(manager: &impl ServiceManager) -> Result<bool, ServiceError> {
    let status = manager.query(&["is-enabled", UNIT])?;
    match status.trim() {
        state if is_enabled_state(state) => Ok(true),
        "disabled" | "masked" | "masked-runtime" | "static" | "not-found" | "alias"
        | "indirect" | "generated" | "transient" | "linked" | "linked-runtime" => Ok(false),
        other => Err(ServiceError::UnitState(other.to_owned())),
    }
}

/// `is-enabled` output that means the unit starts at login.
fn is_enabled_state(status: &str) -> bool {
    matches!(status, "enabled" | "enabled-runtime")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_state_classifies_systemd_activity_states() {
        for (word, expected) in [
            ("active", Some(SystemdUnitState::Active)),
            ("reloading", Some(SystemdUnitState::Active)),
            ("refreshing", Some(SystemdUnitState::Active)),
            ("failed", Some(SystemdUnitState::Failed)),
            ("inactive", Some(SystemdUnitState::Inactive)),
            ("activating", Some(SystemdUnitState::Activating)),
            ("deactivating", Some(SystemdUnitState::Deactivating)),
            ("maintenance", Some(SystemdUnitState::Deactivating)),
            ("unknown", None),
        ] {
            assert_eq!(unit_state(word), expected, "{word}");
        }
    }

    #[test]
    fn a_child_past_the_bound_is_killed_and_reported_as_a_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let pid_file = dir.path().join("pid");
        let mut command = Command::new("sh");
        command
            .arg("-c")
            .arg("echo $$ > \"$1\"; exec sleep 30")
            .arg("sh")
            .arg(&pid_file);
        let started = std::time::Instant::now();
        assert_eq!(
            output_within(command, Duration::from_millis(500)).unwrap_err(),
            ServiceError::Timeout
        );
        assert!(started.elapsed() < Duration::from_secs(5));
        let pid = std::fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .to_owned();
        let alive = Command::new("kill")
            .args(["-0", &pid])
            .stderr(Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(!alive, "pid {pid} still alive after the timeout");
    }

    #[test]
    fn a_child_inside_the_bound_returns_its_piped_output() {
        let mut command = Command::new("echo");
        command.arg("enabled");
        let output = output_within(command, Duration::from_secs(10)).unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "enabled");
    }
}
