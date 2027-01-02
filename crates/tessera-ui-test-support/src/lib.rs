// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared test support for UI models and providers.

pub use pretty_assertions::{assert_eq, assert_ne};
pub use tessera_backend_test_support::expected_panic::expect_refusal;
#[cfg(windows)]
pub use tessera_backend_test_support::live_session::needs_disposable_desktop;
pub use tessera_backend_test_support::own_windows::OwnWindows;
pub use tessera_backend_test_support::report;
#[cfg(windows)]
pub use tessera_backend_test_support::windows_live;
pub mod adapters;
pub mod conformance;
pub mod first_frame;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod test_support;

#[cfg(target_os = "macos")]
pub fn press_notice_button(label: &str) -> Option<bool> {
    macos::press_own_button(label)
}

#[cfg(not(target_os = "macos"))]
pub fn press_notice_button(_: &str) -> Option<bool> {
    None
}

use tessera_ui::*;
