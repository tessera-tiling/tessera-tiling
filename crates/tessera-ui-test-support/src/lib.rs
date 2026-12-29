// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared test support for UI models and providers.

pub use pretty_assertions::{assert_eq, assert_ne};
pub use tessera_backend_test_support::expected_panic::expect_refusal;
pub use tessera_backend_test_support::report;
#[cfg(windows)]
pub use tessera_backend_test_support::windows_live;
pub mod adapters;
pub mod conformance;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod test_support;

use tessera_ui::*;
