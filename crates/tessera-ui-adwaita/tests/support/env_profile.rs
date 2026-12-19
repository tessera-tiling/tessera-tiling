// SPDX-License-Identifier: GPL-3.0-or-later
//! The profile guard of the live tests.
#![allow(dead_code, unused_imports)]

pub use tessera_ui_test_support::test_support::test_env::{require_profile, unrun_line};

/// Profiles with a window manager.
pub const WM_PROFILES: &[&str] = &["x11", "gnome-wayland", "all"];
