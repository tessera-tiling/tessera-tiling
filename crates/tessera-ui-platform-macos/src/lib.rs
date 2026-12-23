// SPDX-License-Identifier: GPL-3.0-or-later
//! The macOS services of Tessera's user interface.
//!
//! The `NSStatusItem` tray, the `UserNotifications` backend, the LaunchAgent autostart, the
//! `NSApplication` run loop with its main menu, and the layout thumbnails drawn with
//! `NSImage` are OS mechanisms, not toolkit widgets. They implement the toolkit-neutral ports
//! of `tessera-ui` and decide no UI behaviour; the AppKit provider (`tessera-ui-macos`) and the
//! iced provider (`tessera-ui-iced`) both consume them, so no provider depends on another.
//! Off macOS the AppKit calls keep an inert behaviour and the crate still builds.
//!
//! `unsafe` lives only here and in `tessera-ui-macos`; every block carries a `SAFETY` comment.

#![deny(unsafe_code)]

#[allow(unsafe_code)]
pub mod app_menu;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub mod appearance;
/// Login-item support: the launch agent, the service that drives it and the native backend.
pub mod autostart {
    pub mod agent;
    #[allow(unsafe_code)]
    pub mod backend;
    pub mod service;
}
pub mod error;
pub mod fault;
#[allow(unsafe_code)]
pub mod notification;
#[allow(unsafe_code)]
pub mod permission;
#[allow(unsafe_code)]
pub mod reopen;
#[allow(unsafe_code)]
pub mod runloop;
#[allow(unsafe_code)]
pub mod thumbnail;
#[allow(unsafe_code)]
pub mod tray;

pub use error::NativeError;
