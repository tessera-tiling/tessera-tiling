// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral `tessera-ui` desktop service trait implementations for Linux FreeDesktop.

use std::process::Command;

use tessera_ui::application::catalog::{ApplicationCatalog, RgbaIcon};
use tessera_ui::application::{FreedesktopAlertTool, run_freedesktop_fatal_alert};
use tessera_ui::{
    FatalAlert, FatalAlertError, InstanceClaim, SingleInstanceError, SingleInstanceGuard,
    SingleInstancePort,
};

/// FreeDesktop `.desktop` application catalog backed by `freedesktop-desktop-entry`.
#[derive(Clone, Copy, Debug, Default)]
pub struct FreedesktopApplicationCatalog;

impl ApplicationCatalog for FreedesktopApplicationCatalog {
    fn load_icon(&self, _app_id: &str, _size: u32) -> Option<RgbaIcon> {
        None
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

fn run_fatal_alert(
    title: &str,
    message: &str,
    mut run: impl FnMut(&str, &[&str]) -> bool,
) -> Result<(), FatalAlertError> {
    run_freedesktop_fatal_alert(|tool| match tool {
        FreedesktopAlertTool::Zenity => {
            run("zenity", &["--error", "--title", title, "--text", message])
        }
        FreedesktopAlertTool::Kdialog => run("kdialog", &["--title", title, "--error", message]),
        FreedesktopAlertTool::NotifySend => run("notify-send", &["-u", "critical", title, message]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_is_the_primary_instance_and_the_catalog_has_no_icons() {
        let guard = UnixSingleInstanceGuard::new(true);
        assert!(guard.is_primary());
        assert!(matches!(
            LinuxSingleInstancePort.acquire(),
            Ok(InstanceClaim::Primary(g)) if g.is_primary()
        ));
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
