// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral `tessera-ui` desktop service trait implementations for Linux FreeDesktop.

use std::process::Command;

use tessera_ui::application::catalog::{ApplicationCatalog, RgbaIcon};
use tessera_ui::autostart::service::{
    DesktopServiceManager, ServiceStatusReport, ServiceUnitAction, ServiceUnitError,
    ServiceUnitStatus,
};
use tessera_ui::{
    FatalAlert, FatalAlertError, InstanceClaim, SingleInstanceError, SingleInstanceGuard,
    SingleInstancePort,
};

use crate::autostart::{ServiceManager, Systemctl, UNIT};

/// FreeDesktop `.desktop` application catalog backed by `freedesktop-desktop-entry`.
#[derive(Clone, Copy, Debug, Default)]
pub struct FreedesktopApplicationCatalog;

impl ApplicationCatalog for FreedesktopApplicationCatalog {
    fn load_icon(&self, _app_id: &str, _size: u32) -> Option<RgbaIcon> {
        None
    }
}

/// `systemd --user` implementation of [`DesktopServiceManager`].
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemdServiceManager;

impl DesktopServiceManager for SystemdServiceManager {
    fn unit_name(&self) -> &str {
        UNIT
    }

    fn status(&self) -> Result<ServiceStatusReport, ServiceUnitError> {
        let installed = Systemctl
            .unit_exists(UNIT)
            .map_err(|e| ServiceUnitError::CommandFailed(e.to_string()))?;
        if !installed {
            return Ok(ServiceStatusReport::new(
                UNIT,
                ServiceUnitStatus::NotInstalled,
                false,
            ));
        }
        let active = Systemctl
            .query(&["is-active", UNIT])
            .unwrap_or_default()
            .trim()
            .to_owned();
        let enabled = Systemctl
            .query(&["is-enabled", UNIT])
            .is_ok_and(|out| out.trim() == "enabled");
        let status = match active.as_str() {
            "active" => ServiceUnitStatus::Active,
            "failed" => ServiceUnitStatus::Failed(active),
            _ => ServiceUnitStatus::Inactive,
        };
        Ok(ServiceStatusReport::new(UNIT, status, enabled))
    }

    fn apply(&self, action: ServiceUnitAction) -> Result<(), ServiceUnitError> {
        let args: &[&str] = match action {
            ServiceUnitAction::Install => &["daemon-reload"],
            ServiceUnitAction::EnableNow => &["enable", "--now", UNIT],
            ServiceUnitAction::DisableNow => &["disable", "--now", UNIT],
            ServiceUnitAction::Restart => &["restart", UNIT],
            ServiceUnitAction::Uninstall => &["disable", "--now", UNIT],
        };
        Systemctl
            .run(args)
            .map_err(|e| ServiceUnitError::CommandFailed(e.to_string()))
    }
}

/// Single-instance guard for Linux sessions.
#[derive(Clone, Copy, Debug)]
pub struct UnixSingleInstanceGuard {
    primary: bool,
}

impl UnixSingleInstanceGuard {
    /// Creates a guard recording whether this process holds the primary lock.
    #[must_use]
    pub const fn new(primary: bool) -> Self {
        Self { primary }
    }
}

impl SingleInstanceGuard for UnixSingleInstanceGuard {
    fn is_primary(&self) -> bool {
        self.primary
    }
}

/// [`SingleInstancePort`] for Linux sessions where `GApplication` arbitrates uniqueness.
#[derive(Clone, Copy, Debug, Default)]
pub struct LinuxSingleInstancePort;

impl SingleInstancePort for LinuxSingleInstancePort {
    fn acquire(&self) -> Result<InstanceClaim, SingleInstanceError> {
        Ok(InstanceClaim::Primary(Box::new(
            UnixSingleInstanceGuard::new(true),
        )))
    }
}

/// Graphical fatal alert surface for Linux desktops (`zenity`, `kdialog`, or `notify-send`).
#[derive(Clone, Copy, Debug, Default)]
pub struct FreedesktopFatalAlert;

impl FatalAlert for FreedesktopFatalAlert {
    fn show_fatal_alert(&self, title: &str, message: &str) -> Result<(), FatalAlertError> {
        run_fatal_alert(title, message, |program, args| {
            Command::new(program)
                .args(args)
                .status()
                .is_ok_and(|status| status.success())
        })
    }
}
/// Tries graphical alert tools in order, stopping at the first successful delivery.
fn run_fatal_alert(
    title: &str,
    message: &str,
    mut run: impl FnMut(&str, &[&str]) -> bool,
) -> Result<(), FatalAlertError> {
    if run("zenity", &["--error", "--title", title, "--text", message])
        || run("kdialog", &["--title", title, "--error", message])
        || run("notify-send", &["-u", "critical", title, message])
    {
        Ok(())
    } else {
        Err(FatalAlertError::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_instance_and_unit_name_are_exposed() {
        let guard = UnixSingleInstanceGuard::new(true);
        assert!(guard.is_primary());
        assert!(matches!(
            LinuxSingleInstancePort.acquire(),
            Ok(InstanceClaim::Primary(g)) if g.is_primary()
        ));
        assert_eq!(SystemdServiceManager.unit_name(), UNIT);
        let catalog = FreedesktopApplicationCatalog;
        assert_eq!(catalog.load_icon("org.example.Missing", 32), None);
    }
    #[test]
    fn single_instance_guard_reports_secondary_process() {
        assert!(!UnixSingleInstanceGuard::new(false).is_primary());
    }

    #[test]
    fn fatal_alert_tries_tools_in_order_and_stops_on_success() {
        let mut calls = Vec::new();
        let result = run_fatal_alert("title", "message", |program, args| {
            calls.push((
                program.to_owned(),
                args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>(),
            ));
            program == "kdialog"
        });

        assert!(result.is_ok());
        assert_eq!(
            calls,
            vec![
                (
                    "zenity".to_owned(),
                    vec![
                        "--error".to_owned(),
                        "--title".to_owned(),
                        "title".to_owned(),
                        "--text".to_owned(),
                        "message".to_owned(),
                    ],
                ),
                (
                    "kdialog".to_owned(),
                    vec![
                        "--title".to_owned(),
                        "title".to_owned(),
                        "--error".to_owned(),
                        "message".to_owned(),
                    ],
                ),
            ]
        );
    }

    #[test]
    fn fatal_alert_fails_when_no_tool_delivers() {
        let mut calls = Vec::new();
        let result = run_fatal_alert("title", "message", |program, _| {
            calls.push(program.to_owned());
            false
        });

        assert!(matches!(result, Err(FatalAlertError::Failed)));
        assert_eq!(calls, ["zenity", "kdialog", "notify-send"]);
    }
}
