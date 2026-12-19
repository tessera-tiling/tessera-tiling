// SPDX-License-Identifier: GPL-3.0-or-later
//! Login-item support: the launch agent, the service that drives it and the native autostart backend.

pub mod agent;
#[allow(unsafe_code)]
pub mod backend;
pub mod service;

#[cfg(target_os = "macos")]
use std::path::Path;

#[cfg(target_os = "macos")]
use tessera_ui::autostart::service::{
    DesktopServiceManager, ServiceStatusReport, ServiceUnitAction, ServiceUnitError,
    ServiceUnitStatus,
};

#[cfg(target_os = "macos")]
use service::{LaunchAgentService, ServiceAction, ServiceError, SystemLaunchctl};

/// User-session LaunchAgent service manager implementing [`DesktopServiceManager`].
#[cfg(target_os = "macos")]
pub struct LaunchdServiceManager {
    inner: LaunchAgentService<SystemLaunchctl>,
}

#[cfg(target_os = "macos")]
impl LaunchdServiceManager {
    /// Creates a manager for `<home>/Library/LaunchAgents/<label>.plist`.
    pub fn new(
        home: &Path,
        label: &str,
        executable: impl Into<std::path::PathBuf>,
        uid: u32,
    ) -> Self {
        Self {
            inner: LaunchAgentService::new(home, label, executable, uid, SystemLaunchctl),
        }
    }
}

#[cfg(target_os = "macos")]
impl DesktopServiceManager for LaunchdServiceManager {
    fn unit_name(&self) -> &str {
        self.inner.label()
    }

    fn status(&self) -> Result<ServiceStatusReport, ServiceUnitError> {
        let status = self.inner.status().map_err(map_service_error)?;
        let unit_status = if status.active {
            ServiceUnitStatus::Active
        } else if !status.installed {
            ServiceUnitStatus::NotInstalled
        } else {
            ServiceUnitStatus::Inactive
        };
        Ok(ServiceStatusReport::new(
            self.unit_name(),
            unit_status,
            status.installed,
        ))
    }

    fn apply(&self, action: ServiceUnitAction) -> Result<(), ServiceUnitError> {
        let mapped = match action {
            ServiceUnitAction::Install => ServiceAction::Install,
            ServiceUnitAction::EnableNow => ServiceAction::Enable,
            ServiceUnitAction::DisableNow => ServiceAction::Disable,
            ServiceUnitAction::Restart => ServiceAction::Restart,
            ServiceUnitAction::Uninstall => ServiceAction::Uninstall,
        };
        self.inner.run(mapped).map_err(map_service_error)
    }
}

#[cfg(target_os = "macos")]
fn map_service_error(err: ServiceError) -> ServiceUnitError {
    match err {
        ServiceError::Io(e) => ServiceUnitError::CommandFailed(e.to_string()),
        ServiceError::Autostart(e) => ServiceUnitError::CommandFailed(e.to_string()),
        ServiceError::Launchctl { detail, .. } => ServiceUnitError::CommandFailed(detail),
        ServiceError::NotInstalled(p) | ServiceError::Foreign(p) => {
            ServiceUnitError::CommandFailed(p.display().to_string())
        }
    }
}
