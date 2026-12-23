// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita provider of Tessera's user interface.
//!
//! The provider loads `libadwaita-1.so.0` at run time, so the binary never
//! links it, and builds on the GTK family of `tessera-ui-gtk-toolkit`. This crate is
//! the only one allowed `unsafe`, confined to `loader`. The probe checks
//! that the library loads, is at least `MINIMUM_VERSION`, and names
//! everything in `ADW_CONTRACT`; `AdwProvider`
//! then opens the GTK runtime with the libadwaita rows of `widgets`.

#![deny(unsafe_code)]
#![cfg(target_os = "linux")]

pub mod error;
#[cfg(test)]
mod hud;
pub mod peers;
pub mod platform;
pub mod preferences;
pub mod profile;
pub mod provider;
pub mod runtime;
#[cfg(test)]
#[path = "../tests/support/child.rs"]
mod test_child;
#[cfg(test)]
#[path = "../tests/support/test_env.rs"]
mod test_env;
#[cfg(test)]
pub(crate) use tessera_ui_test_support::test_support::test_env::DISPLAY_PROFILES;
#[cfg(test)]
mod test_support;

pub use profile::AdwProfile;
pub use provider::{AdwLook, AdwProvider, look};

#[cfg(test)]
#[test]
fn shortcuts_panel_conforms() {
    tessera_ui_test_support::conformance::assert_guide(
        Some("adwaita"),
        tessera_ui_gtk_toolkit::guide_tree,
    );
}
