// SPDX-License-Identifier: GPL-3.0-or-later
//! Entry point of the AppKit status menu preview; a no-op off macOS so
//! `cargo build --workspace --all-targets` stays green on Linux.

#[cfg(target_os = "macos")]
mod imp;
#[cfg(target_os = "macos")]
mod late;

#[cfg(target_os = "macos")]
fn main() {
    imp::main();
}

#[cfg(not(target_os = "macos"))]
fn main() {}
