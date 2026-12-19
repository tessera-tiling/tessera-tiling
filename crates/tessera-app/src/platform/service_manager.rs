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
