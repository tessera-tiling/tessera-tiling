// SPDX-License-Identifier: GPL-3.0-or-later
//! `systemctl --user` as the mechanism runs it: the unit path and quiet command failures.
#![cfg(target_os = "linux")]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

#[path = "support/test_env.rs"]
mod test_env;

use tessera_ui_platform_freedesktop::autostart::{
    ServiceError, ServiceManager, Systemctl, user_unit_path,
};

/// Resolving the user unit path is a query: it must not create directories.
#[test]
fn resolving_the_unit_path_creates_no_directory() {
    let config_home = tempfile::tempdir().unwrap();

    let path = user_unit_path(config_home.path());

    assert_eq!(
        path,
        config_home.path().join("systemd/user/tessera.service")
    );
    assert!(
        !config_home.path().join("systemd").exists(),
        "a read-only query must leave the config directory untouched"
    );
}

fn install_fake(dir: &Path, script: &str) {
    let path = dir.join("systemctl");
    std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// The run reaches `Systemctl` as a child whose `PATH` holds only the fake. The real
/// `systemctl` is never reached.
#[test]
fn a_failed_quiet_command_reports_trimmed_stderr_or_the_exit_status() {
    if !test_env::is_rerun() {
        let bin = tempfile::tempdir().unwrap();
        let args = [
            "a_failed_quiet_command_reports_trimmed_stderr_or_the_exit_status",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ];
        let status = test_env::rerun_with_env(&args, &[("PATH", bin.path().as_os_str())], &[]);
        assert!(status.success(), "the child run failed: {status}");
        return;
    }
    let bin = std::path::PathBuf::from(std::env::var_os("PATH").unwrap());

    install_fake(&bin, "echo 'Failed to connect to bus' >&2; exit 1");
    assert_eq!(
        Systemctl.run(&["enable", "tessera.service"]).unwrap_err(),
        ServiceError::Detail("Failed to connect to bus".into())
    );

    install_fake(&bin, "exit 3");
    assert_eq!(
        Systemctl.run(&["enable", "tessera.service"]).unwrap_err(),
        ServiceError::ExitStatus(Some(3))
    );
}
