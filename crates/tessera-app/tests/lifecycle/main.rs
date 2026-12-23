// SPDX-License-Identifier: GPL-3.0-or-later
//! Configuration, platform directories, startup, observation hardening and errors.

mod broken_configuration_live;
mod config;
mod error_app_error;
mod error_reason_text;
// Full screen as KWin, Mutter and Win32 report it; macOS has its own Smoke-bundle harness.
mod first_question;
#[cfg(any(windows, all(unix, not(target_os = "macos"))))]
mod fullscreen_listed_live;
mod launcher_contract;
#[cfg(any(windows, target_os = "linux"))]
mod live_client;
mod observe_hardening;
mod platform_dirs;
#[cfg(target_os = "macos")]
mod platform_macos;
#[cfg(unix)]
mod platform_trust;
mod shortcuts_panel_live;
