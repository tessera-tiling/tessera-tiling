// SPDX-License-Identifier: Elastic-2.0
//! The AppKit preferences preview with the Pro pages; a no-op off macOS.

#[cfg(target_os = "macos")]
#[path = "../../../tessera-ui-macos/examples/preferences_preview/dump.rs"]
mod dump;
#[cfg(target_os = "macos")]
#[path = "../../../tessera-ui-macos/examples/preferences_preview/imp.rs"]
mod imp;

#[cfg(target_os = "macos")]
fn main() {
    imp::main(tessera_pro_preview::for_capture());
}

#[cfg(not(target_os = "macos"))]
fn main() {}
