// SPDX-License-Identifier: GPL-3.0-or-later
//! Start with the session on a freedesktop desktop: the XDG autostart entry the
//! session launches and the systemd user unit, behind `AutostartProvider`, and
//! why a service or autostart operation failed, as the mechanism knows it.

mod entry;
mod provider;
mod systemd;

pub use entry::is_managed_autostart_entry;
pub use provider::{AutostartPaths, ShippedFiles, XdgSystemdAutostart, set_autostart_enabled};
pub use systemd::{
    ServiceManager, ServiceVerb, Systemctl, SystemdUnitState, UNIT, UnitStatus, execute,
    is_autostart_enabled_with, render_unit, unit_state, unit_status, user_unit_path,
};

/// A service or autostart operation failed.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ServiceError {
    /// A file or process operation failed; the text is the system's.
    #[error("{0}")]
    Io(String),
    /// The service manager exited with this status (`None`: killed by a signal).
    #[error("exit status {0:?}")]
    ExitStatus(Option<i32>),
    /// The service manager failed and said why.
    #[error("{0}")]
    Detail(String),
    /// This path cannot be used (not absolute, not Tessera's, not a file).
    #[error("{}", .0.display())]
    Path(std::path::PathBuf),
    /// The managed autostart entry has no `Exec=` line.
    #[error("the autostart entry has no Exec line")]
    EntryExec,
    /// `systemctl is-enabled` answered a state this build does not know.
    #[error("unit state {0}")]
    UnitState(String),
    /// `systemctl` did not answer within its bound and was killed.
    #[error("the service manager did not answer in time")]
    Timeout,
}

impl From<std::io::Error> for ServiceError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}
