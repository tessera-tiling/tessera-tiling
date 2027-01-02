// SPDX-License-Identifier: Elastic-2.0
//! The plain GTK preferences preview with the Pro pages; a no-op off Linux.

#[cfg(target_os = "linux")]
#[path = "../../../tessera-ui-gtk-toolkit/examples/preferences_preview.rs"]
#[allow(dead_code)]
mod public;

#[cfg(target_os = "linux")]
fn main() {
    public::imp::main(tessera_pro_preview::for_capture());
}

#[cfg(not(target_os = "linux"))]
fn main() {}
