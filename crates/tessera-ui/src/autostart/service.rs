// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral contract for user-session service managers (systemd user, launchd, etc.).

/// Lifecycle action requested on a user-session service unit.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ServiceUnitAction {
    Install,
    EnableNow,
    DisableNow,
    Restart,
    Uninstall,
}

/// Observed state of a user-session service unit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ServiceUnitStatus {
    Active,
    Inactive,
    NotInstalled,
    Failed(String),
    Activating,
    Deactivating,
}

impl ServiceUnitStatus {
    /// Classifies a recognized `systemctl is-active` word.
    #[must_use]
    pub fn from_state_word(word: &str) -> Option<Self> {
        match word {
            "active" | "reloading" | "refreshing" => Some(Self::Active),
            "failed" => Some(Self::Failed(word.into())),
            "inactive" => Some(Self::Inactive),
            "activating" => Some(Self::Activating),
            "deactivating" | "maintenance" => Some(Self::Deactivating),
            _ => None,
        }
    }

    /// A systemctl query can return useful state on stdout with a nonzero exit.
    /// For example, `is-enabled` can exit 1 for `disabled` or 4 for `not-found`.
    #[must_use]
    pub fn query_has_answer(stdout: &str, command_succeeded: bool) -> bool {
        command_succeeded || !stdout.trim().is_empty()
    }
}

/// Rich status report returned by [`DesktopServiceManager::status`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServiceStatusReport {
    pub unit_name: String,
    pub status: ServiceUnitStatus,
    pub autostart_enabled: bool,
}

impl ServiceStatusReport {
    /// Constructs a [`ServiceStatusReport`].
    #[must_use]
    pub fn new(
        unit_name: impl Into<String>,
        status: ServiceUnitStatus,
        autostart_enabled: bool,
    ) -> Self {
        Self {
            unit_name: unit_name.into(),
            status,
            autostart_enabled,
        }
    }
}

/// Typed errors emitted by [`DesktopServiceManager`] implementations.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ServiceUnitError {
    #[error("error-app-platform-unsupported: {0}")]
    Unsupported(&'static str),
    #[error("error-app-operation-permission-required: {0}")]
    PermissionDenied(String),
    #[error("error-app-service-timeout: {0}")]
    TimedOut(String),
    #[error("error-app-service-failed: {0}")]
    CommandFailed(String),
}

/// Manages the Tessera user-session background service unit.
pub trait DesktopServiceManager {
    /// Canonical unit or agent identifier managed by this provider.
    fn unit_name(&self) -> &str;
    /// Queries the current status of the unit.
    fn status(&self) -> Result<ServiceStatusReport, ServiceUnitError>;
    /// Applies a lifecycle action to the unit.
    fn apply(&self, action: ServiceUnitAction) -> Result<(), ServiceUnitError>;
}
