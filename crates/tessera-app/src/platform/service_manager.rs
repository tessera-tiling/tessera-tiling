// SPDX-License-Identifier: GPL-3.0-or-later
//! Telling the service manager about the daemon's lifecycle: systemd on Linux
//! (`sd-notify`); macOS and Windows have no equivalent for a user process.

use std::time::Duration;

use crate::runtime::daemon::Notification;

/// Sends `state` to the service manager. Where there is none, there is nobody to tell.
#[cfg(target_os = "linux")]
pub fn notify_service_manager(state: Notification) -> std::io::Result<()> {
    let state = match state {
        Notification::Ready => sd_notify::NotifyState::Ready,
        Notification::Reloading => sd_notify::NotifyState::Reloading,
        Notification::Watchdog => sd_notify::NotifyState::Watchdog,
        Notification::Stopping => sd_notify::NotifyState::Stopping,
    };
    sd_notify::notify(&[state])
}

/// No service-manager protocol exists here, so there is nobody to tell.
#[cfg(not(target_os = "linux"))]
#[allow(clippy::unnecessary_wraps)]
pub fn notify_service_manager(_state: Notification) -> std::io::Result<()> {
    Ok(())
}

/// Half the systemd watchdog period, when systemd armed one.
#[cfg(target_os = "linux")]
pub fn service_watchdog_interval() -> Option<Duration> {
    sd_notify::watchdog_enabled().map(|duration| duration / 2)
}

/// No watchdog off Linux.
#[cfg(not(target_os = "linux"))]
pub fn service_watchdog_interval() -> Option<Duration> {
    None
}

/// A supervisor restarts a failed process. An interactive launch must stay open.
pub fn supervised() -> bool {
    if cfg!(target_os = "linux") {
        return our_watchdog(
            std::env::var("WATCHDOG_USEC").ok().as_deref(),
            std::env::var("WATCHDOG_PID").ok().as_deref(),
            std::process::id(),
        );
    }
    cfg!(target_os = "macos") && launch_agent(std::env::var("XPC_SERVICE_NAME").ok().as_deref())
}

fn our_watchdog(usec: Option<&str>, pid: Option<&str>, current: u32) -> bool {
    usec.and_then(|v| v.parse::<u64>().ok())
        .is_some_and(|v| v > 0)
        && pid.is_none_or(|v| v.parse::<u32>() == Ok(current))
}
fn launch_agent(name: Option<&str>) -> bool {
    name == Some("app.tesseratiling.Tessera")
}

#[test]
fn only_the_tessera_launch_agent_is_supervised() {
    assert!(launch_agent(Some("app.tesseratiling.Tessera")));
    assert!(!launch_agent(Some("application.other")));
    assert!(!launch_agent(None));
}

#[test]
fn supervised_only_by_our_own_watchdog() {
    assert!(our_watchdog(Some("1000000"), Some("41"), 41));
    assert!(!our_watchdog(Some("1000000"), Some("42"), 41));
    assert!(!our_watchdog(Some("0"), None, 41));
    assert!(!our_watchdog(None, None, 41));
}
