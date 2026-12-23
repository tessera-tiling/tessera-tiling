// SPDX-License-Identifier: Elastic-2.0
//! The launchers a window-session restore starts missing applications with.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
// The live restore polls with `rustix`. AppKit reads displays only on the main thread, which
// libtest never runs a test on: macOS runs it as `smoke_macos_live_restore`.
#[cfg(target_os = "linux")]
mod window_sessions_live;

#[cfg(windows)]
mod windows;

#[cfg(any(windows, target_os = "linux"))]
mod working_set;
