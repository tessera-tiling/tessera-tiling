// SPDX-License-Identifier: GPL-3.0-or-later
//! AppKit UI provider for Tessera on macOS (`NSWindow`, `NSPanel`, `NSStatusItem`).
//!
//! Realizes the trees the toolkit-neutral `tessera-ui` declares with native AppKit controls.
//! Every visible title, label, description, HUD banner, and accessibility
//! description is resolved from the `tessera-i18n` catalogs with zero
//! hardcoded user-facing prose.

#![deny(unsafe_code)]
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod announce;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod clipboard;
mod error;
#[allow(unsafe_code)]
mod hud;
pub use hud::AppKitHudSurface;
#[cfg(target_os = "macos")]
#[doc(hidden)]
pub use hud::ComparisonProbe;
#[cfg(target_os = "macos")]
pub use hud::NativeHud;
#[cfg(target_os = "macos")]
#[doc(hidden)]
pub use hud::notice_title_for_test;
#[cfg(target_os = "macos")]
#[doc(hidden)]
pub use hud::panel::panel_for_test;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub mod peers;
mod platform;
pub mod preferences;
pub mod profile;
mod provider;
mod runtime;
#[cfg(target_os = "macos")]
mod translation;
/// The layout thumbnails drawn in the status menu.
#[cfg(target_os = "macos")]
pub use platform::thumbnail;
pub(crate) use tessera_ui_platform_macos::notification::UserNotificationCenterBackend;
pub(crate) use tessera_ui_platform_macos::tray;

/// Listens to the VoiceOver announcements posted on this thread.
#[cfg(target_os = "macos")]
pub use announce::set_announcement_tap;
pub use error::PrefsError;
#[cfg(target_os = "macos")]
pub use platform::host_facts::host_facts;
pub use platform::host_facts::{HostFacts, Signing, bundle_of};
pub use platform::{AppKitApplicationCatalog, AppKitEnvironmentAppearance};
pub use preferences::permission::accessibility_trusted;
/// Marks the preferences window stale without opening it, and reads the core's state of the
/// open window: the inspection port of a harness.
#[cfg(target_os = "macos")]
pub use preferences::render::{PageForTest, page_for_test};
/// Forces "Reduce motion" on or off, or back to the system's with `None`.
#[cfg(target_os = "macos")]
pub use preferences::widgets::motion::set_reduce_motion_for_test;
/// Tells a harness when a window of the preferences was ordered front, and in which state, and
/// lets it choose the Dock-free policy for shown windows.
#[cfg(target_os = "macos")]
pub use preferences::widgets::{
    FrontOrdered, set_front_tap, set_shown_window_policy, set_unseen_windows_for_test,
};
#[cfg(all(target_os = "macos", debug_assertions))]
pub use preferences::window::take_page_refits_for_test;
#[cfg(target_os = "macos")]
pub use preferences::window::{MacHarness, ShellFacts, mark_stale_for_test, shell_for_test};
#[cfg(target_os = "macos")]
pub use preferences::window::{
    folder_choice_for_test, folder_panel_for_test, folder_path_for_test,
};
#[cfg(target_os = "macos")]
pub use profile::AppKitProfile;
pub use profile::AxRole;
pub use provider::{APPKIT_PROVIDER_ID, AppKitProviderFactory, AppKitUiProvider};
#[cfg(target_os = "macos")]
pub use runtime::MacSystemAppearance;
pub use runtime::{AppKitRuntimeAdapter, PasteboardTarget};
