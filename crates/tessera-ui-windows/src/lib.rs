// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows UI provider for Tessera: the WinUI 3 Preferences window and its fluent peers.
//!
//! Windows OS services (notification-area tray, AppNotification toasts, Registry `Run` autostart,
//! HUD overlay window, Win32 message-loop runtime, clipboard, single-instance mutex, fatal alert,
//! and GDI helpers) live in `tessera-ui-platform-windows` so `tessera-ui-iced` shares them without
//! depending on this provider.
//!
//! Every visible title, label, description and HUD banner is resolved from the `tessera-i18n`
//! catalogs with zero hardcoded user-facing prose.

// Safe Rust everywhere except `platform/`, the one module of Win32 FFI.
#![cfg_attr(not(windows), forbid(unsafe_code))]
// Win32-only items are unused on other hosts, where only the neutral logic is compiled and tested.
#![cfg_attr(not(windows), allow(dead_code))]

mod error;
mod hud;
mod panel;
mod peers;
#[cfg(windows)]
pub mod platform;
#[doc(hidden)]
pub mod preferences;
mod profile;
pub mod provider;
mod runtime;

pub use error::Win32PreferencesError;
pub use hud::WinUiSessionHud;
pub use peers::{WinUiDialogPeer, WinUiPeer, WinUiSheetPeer, WinUiToolkitFactory};
pub use profile::{PrefsMetrics, WinUiProfile, WinUiTranslation};
pub use provider::{WINUI_PROVIDER_ID, WinUiProviderFactory};
pub use runtime::*;
