// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows OS services for Tessera's user interface: notification-area tray, Windows App SDK
//! toast notifications, Registry `Run` autostart, layered HUD overlay, Win32 message-loop runtime,
//! clipboard, single-instance mutex, fatal alert, and GDI/FFI helpers.
//!
//! Shared by `tessera-ui-windows` and `tessera-ui-iced` so no UI provider depends on another.

#![cfg_attr(not(windows), forbid(unsafe_code))]
// Win32-only items are unused on other hosts, where only the OS-neutral logic is compiled and tested.
#![cfg_attr(not(windows), allow(dead_code))]

pub mod app_icon;
pub mod appearance;
pub mod autostart;
#[cfg(windows)]
pub mod clipboard;
pub mod error;
#[cfg(windows)]
pub mod folder;
pub mod guard;
pub mod hud;
pub mod notification;
#[cfg(windows)]
pub mod process;
pub mod render;
pub mod runtime;
pub mod shell;
pub mod tray;
pub mod util;
#[cfg(windows)]
mod window;

pub use appearance::{
    Win32KeyCaptureTranslator, Win32KeyEvent, WindowsApplicationCatalog,
    WindowsEnvironmentAppearance, WindowsFatalAlert, WindowsSystemAppearance, accent_shade,
    contrast_theme, preview_accent, publish_accent_in_force, system_accent, system_raw_accent,
};
pub use autostart::*;
pub use error::{
    ErrorLog, NativeFailure, Win32NativeError, Win32UiError, WinUiBootstrapError,
    WinUiCallbackFailure,
};
pub use hud::Win32HudSurface;
#[cfg(windows)]
pub use tray::Win32TrayHost;

/// Claims the per-session single-instance mutex `Local\<name>`: `Ok(false)`
/// when another controller of this logon session already holds it.
#[cfg(windows)]
pub fn claim_single_instance(name: &str) -> Result<bool, Win32NativeError> {
    process::claim(name)
}

/// Shows the modal error box of a start that failed, for a process with no console to print to.
#[cfg(windows)]
pub fn show_fatal_alert(title: &str, message: &str) -> Result<(), tessera_ui::FatalAlertError> {
    process::show_fatal(title, message)
}
