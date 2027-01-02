// SPDX-License-Identifier: GPL-3.0-or-later
//! The FreeDesktop services of Tessera's user interface.
//!
//! The tray (a StatusNotifierItem published with `ksni`) and the desktop
//! notifications (`notify-rust` over the Desktop Notifications D-Bus API) are
//! freedesktop services, not toolkit widgets. They implement the
//! toolkit-neutral native contracts of `tessera-ui` (`tessera_ui::tray::NativeTrayBackend`,
//! `tessera_ui::notification::NativeNotificationBackend`) and exist only on Linux:
//! on every other target this crate is empty, and `tessera-ui` itself carries
//! neither `ksni` nor `notify-rust`.
//!
//! The session autostart is a freedesktop service too: [`autostart`] holds the XDG autostart
//! entry and the systemd user unit behind `tessera_ui::autostart::AutostartProvider`, with
//! [`DesktopEntry`] and [`atomic_write`] as the files they write.

#![cfg_attr(not(target_os = "linux"), allow(rustdoc::broken_intra_doc_links))]
#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

pub mod atomic_write;
pub mod autostart;
pub mod contracts;
mod desktop_entry;
pub mod icon_dir;
pub mod motion;
pub mod notification;
mod settings;
mod translation;
mod tray;

/// The tray item and menu mapping the tests of `tests/tray_item.rs` and `tests/tray_menu.rs` drive. Not part of the adapter's API.
#[doc(hidden)]
pub mod tray_internals {
    pub use crate::tray::item::PublishedTray;
    pub use crate::tray::menu::{Activate, map_menu};
}

pub use desktop_entry::{DesktopEntry, DesktopEntryError};
pub use notification::{SystemNotificationBackend, system_notification_provider};
pub use settings::{prefers_high_contrast, watch_high_contrast};
pub use tray::{
    FreedesktopTrayHost, SniTrayBackend, gnome, gnome_indicator_tray, running_in_flatpak_sandbox,
    sni_tray_provider,
};
