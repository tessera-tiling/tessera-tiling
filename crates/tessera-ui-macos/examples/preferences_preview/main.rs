// SPDX-License-Identifier: GPL-3.0-or-later
//! Entry point of the AppKit preferences preview; a no-op off macOS so
//! `cargo build --workspace --all-targets` stays green on Linux.

#[cfg(target_os = "macos")]
mod dump;
#[cfg(target_os = "macos")]
mod imp;
#[cfg(target_os = "macos")]
fn main() {
    tessera_ui_test_support::first_frame::print();
    // The fake extension stands in for any extension: its section joins the core ones.
    imp::main(tessera_ui_test_support::test_support::extension::PreviewExtension::fake());
}

#[cfg(not(target_os = "macos"))]
fn main() {}
