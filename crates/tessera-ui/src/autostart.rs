// SPDX-License-Identifier: GPL-3.0-or-later
//! The login-autostart contract every platform's provider implements.

pub mod plan;
pub mod service;
pub mod startup;

pub use plan::{Plan, controller_program, effective_state, is_controller_command, plan_autostart};
pub use service::{
    DesktopServiceManager, ServiceStatusReport, ServiceUnitAction, ServiceUnitError,
    ServiceUnitStatus,
};

use std::time::Duration;

use tessera_i18n::Localizer;

/// Command-line flag passed when starting Tessera via login autostart.
pub const AUTOSTART_ARG: &str = "--autostart";

/// Formats the executable and argument used by login autostart command entries.
pub fn format_autostart_run_command(executable: &str) -> String {
    format!("\"{executable}\" {AUTOSTART_ARG}")
}

/// File name of the controller program the login-autostart entry launches.
pub const CONTROLLER_PROGRAM: &str = "tessera";

/// How long a call to the OS service manager may take before the provider kills it: the callers
/// run on the interface thread, so an unanswered manager must not freeze it.
pub const SERVICE_MANAGER_CALL_TIMEOUT: Duration = Duration::from_secs(10);

/// Time the service-manager adapter allows its killed child to be reaped.
pub const SERVICE_MANAGER_REAP_GRACE: Duration = Duration::from_secs(2);

/// Verified state of the OS login autostart entry.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum AutostartState {
    /// Autostart entry is present and verified on disk or in the registry.
    Enabled,
    /// Autostart entry is verified as absent/disabled.
    Disabled,
    /// Autostart cannot be read or modified (e.g. permission denied or service unavailable).
    Unavailable { reason: AutostartError },
}

impl AutostartState {
    /// Returns `true` when verified as [`Self::Enabled`].
    pub fn is_enabled(&self) -> bool {
        matches!(self, Self::Enabled)
    }

    /// Confirms a systemd login setting only when the readback matches the request.
    /// A request the manager accepted but did not apply is a verification failure.
    pub fn verify_requested(
        unit: &str,
        requested: bool,
        observed: bool,
    ) -> Result<Self, AutostartError> {
        if requested != observed {
            let word = |enabled| if enabled { "enabled" } else { "disabled" };
            return Err(AutostartError::VerificationFailed(format!(
                "{unit}: requested={}, is-enabled={}",
                word(requested),
                word(observed),
            )));
        }
        Ok(if observed {
            Self::Enabled
        } else {
            Self::Disabled
        })
    }

    /// Classifies the `systemctl is-enabled` word, or returns no answer for an unknown word.
    ///
    /// The [systemctl table](https://www.freedesktop.org/software/systemd/man/latest/systemctl.html#is-enabled%20UNIT%E2%80%A6)
    /// distinguishes `linked` and `linked-runtime` from enabled units: a link to a unit outside
    /// the search path does not start it at login. `bad` is documented as never printed.
    #[must_use]
    pub fn from_enabled_status(status: &str) -> Option<Self> {
        match status.trim() {
            "enabled" | "enabled-runtime" => Some(Self::Enabled),
            "disabled" | "masked" | "masked-runtime" | "static" | "not-found" | "alias"
            | "indirect" | "generated" | "transient" | "linked" | "linked-runtime" => {
                Some(Self::Disabled)
            }
            _ => None,
        }
    }
}

/// Typed errors reported by [`AutostartProvider`] operations.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error, serde::Serialize)]
pub enum AutostartError {
    /// Autostart is not supported on this platform.
    #[error("{}: {}", self.message_id().as_str(), .0)]
    Unsupported(&'static str),
    /// OS or service manager denied permission.
    #[error("{}: {}", self.message_id().as_str(), .0)]
    PermissionDenied(String),
    /// The system registered the entry but waits for the user to allow it in its settings.
    #[error("{}", self.message_id().as_str())]
    ApprovalRequired,
    /// Readback verification did not match the expected state, or a foreign entry would be overwritten.
    #[error("{}: {}", self.message_id().as_str(), .0)]
    VerificationFailed(String),
    /// Underlying filesystem or registry command failed.
    #[error("{}: {}", self.message_id().as_str(), .0)]
    IoFailure(String),
}

/// What an [`AutostartError`] is read from: the platform name is a borrowed `&'static str`
/// in the error, so the wire reads it as text and keeps it once.
#[derive(serde::Deserialize)]
enum AutostartErrorWire {
    Unsupported(String),
    PermissionDenied(String),
    ApprovalRequired,
    VerificationFailed(String),
    IoFailure(String),
}

impl<'de> serde::Deserialize<'de> for AutostartError {
    fn deserialize<D: serde::Deserializer<'de>>(reader: D) -> Result<Self, D::Error> {
        AutostartErrorWire::deserialize(reader).map(Self::from)
    }
}

impl From<AutostartErrorWire> for AutostartError {
    fn from(wire: AutostartErrorWire) -> Self {
        match wire {
            AutostartErrorWire::Unsupported(platform) => {
                Self::Unsupported(crate::preferences::wire::interned::keep(platform))
            }
            AutostartErrorWire::PermissionDenied(text) => Self::PermissionDenied(text),
            AutostartErrorWire::ApprovalRequired => Self::ApprovalRequired,
            AutostartErrorWire::VerificationFailed(text) => Self::VerificationFailed(text),
            AutostartErrorWire::IoFailure(text) => Self::IoFailure(text),
        }
    }
}

impl AutostartError {
    /// Catalog message ID for localized rendering.
    pub const fn message_id(&self) -> tessera_i18n::Message {
        match self {
            Self::Unsupported(_) => tessera_i18n::ids::ERROR_APP_PLATFORM_UNSUPPORTED,
            Self::PermissionDenied(_) => tessera_i18n::ids::ERROR_APP_OPERATION_PERMISSION_REQUIRED,
            Self::ApprovalRequired => tessera_i18n::ids::ERROR_APP_AUTOSTART_REQUIRES_APPROVAL,
            Self::VerificationFailed(_) => {
                tessera_i18n::ids::ERROR_APP_OPERATION_INCOMPLETE_OBSERVATION
            }
            Self::IoFailure(_) => tessera_i18n::ids::ERROR_APP_OPERATION_REQUEST_FAILED,
        }
    }

    /// Detail string accompanying the error, if any.
    pub fn detail(&self) -> &str {
        match self {
            Self::Unsupported(platform) => platform,
            Self::ApprovalRequired => "",
            Self::PermissionDenied(reason)
            | Self::VerificationFailed(reason)
            | Self::IoFailure(reason) => reason.as_str(),
        }
    }

    /// Renders the localized error message using `localizer`.
    pub fn text(&self, localizer: &Localizer) -> String {
        let base = localizer.text(self.message_id().as_str());
        let detail = self.detail();
        if detail.is_empty() {
            base
        } else {
            format!("{base}: {detail}")
        }
    }
}

/// Contract for querying and toggling login autostart across operating systems.
pub trait AutostartProvider: Send + Sync {
    /// Returns the current verified autostart state, degrading to [`AutostartState::Unavailable`] on failure.
    fn state(&self) -> AutostartState;

    /// Attempts to enable autostart and verify readback.
    fn try_enable(&self) -> Result<AutostartState, AutostartError>;

    /// Attempts to disable autostart and verify readback.
    fn try_disable(&self) -> Result<AutostartState, AutostartError>;

    /// Queries whether autostart is currently enabled, returning [`AutostartError`] if unavailable.
    fn is_enabled(&self) -> Result<bool, AutostartError> {
        match self.state() {
            AutostartState::Enabled => Ok(true),
            AutostartState::Disabled => Ok(false),
            AutostartState::Unavailable { reason } => Err(reason),
        }
    }

    /// Flips autostart: disables it when currently enabled, enables it otherwise.
    fn try_toggle(&self) -> Result<AutostartState, AutostartError> {
        if self.is_enabled()? {
            self.try_disable()
        } else {
            self.try_enable()
        }
    }

    /// Opens the system panel where the user allows the autostart entry
    /// ([`AutostartError::ApprovalRequired`]).
    fn open_settings(&self) -> Result<(), AutostartError> {
        Err(AutostartError::Unsupported("autostart-settings"))
    }
}

/// Autostart provider that explicitly reports [`AutostartError::Unsupported`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnsupportedAutostartProvider {
    platform: &'static str,
}

impl UnsupportedAutostartProvider {
    pub const fn new(platform: &'static str) -> Self {
        Self { platform }
    }
}

impl AutostartProvider for UnsupportedAutostartProvider {
    fn state(&self) -> AutostartState {
        AutostartState::Unavailable {
            reason: AutostartError::Unsupported(self.platform),
        }
    }

    fn try_enable(&self) -> Result<AutostartState, AutostartError> {
        Err(AutostartError::Unsupported(self.platform))
    }

    fn try_disable(&self) -> Result<AutostartState, AutostartError> {
        Err(AutostartError::Unsupported(self.platform))
    }
}

#[cfg(test)]
mod tests {
    use super::format_autostart_run_command;

    #[test]
    fn formats_login_autostart_run_command() {
        assert_eq!(
            format_autostart_run_command(r"C:\Program Files\Tessera\tessera.exe"),
            r#""C:\Program Files\Tessera\tessera.exe" --autostart"#
        );
    }
}
