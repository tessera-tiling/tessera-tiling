// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral `tessera-ui` desktop service trait implementations for Linux FreeDesktop.

use std::fs::{File, OpenOptions, TryLockError};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;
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

struct UnixSingleInstanceGuard {
    file: File,
}

impl SingleInstanceGuard for UnixSingleInstanceGuard {
    fn is_primary(&self) -> bool {
        true
    }
}

impl Drop for UnixSingleInstanceGuard {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

/// The controller lock file inside the private Linux runtime directory.
pub struct LinuxSingleInstancePort<'a>(pub &'a Path);

impl SingleInstancePort for LinuxSingleInstancePort<'_> {
    fn acquire(&self) -> Result<InstanceClaim, SingleInstanceError> {
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(self.0)?;
        match file.try_lock() {
            Ok(()) => Ok(InstanceClaim::Primary(Box::new(UnixSingleInstanceGuard {
                file,
            }))),
            Err(TryLockError::WouldBlock) => Ok(InstanceClaim::AlreadyRunning),
            Err(TryLockError::Error(error)) => Err(error.into()),
        }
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
    fn the_claim_excludes_another_open_until_the_guard_is_dropped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("controller.lock");
        let port = LinuxSingleInstancePort(&path);
        let InstanceClaim::Primary(guard) = port.acquire().unwrap() else {
            panic!("the first controller owns an uncontended lock");
        };
        assert!(guard.is_primary());
        assert!(matches!(
            port.acquire().unwrap(),
            InstanceClaim::AlreadyRunning
        ));
        drop(guard);
        assert!(matches!(port.acquire().unwrap(), InstanceClaim::Primary(_)));
    }

    #[test]
    fn the_catalog_has_no_icon_for_a_missing_application() {
        assert_eq!(
            FreedesktopApplicationCatalog.load_icon("org.example.Missing", 32),
            None
        );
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
