// SPDX-License-Identifier: Elastic-2.0
//! The libadwaita preferences preview with the Pro pages; a no-op off Linux.

#[cfg(target_os = "linux")]
#[path = "../../../tessera-ui-adwaita/examples/preferences_preview.rs"]
#[allow(dead_code)]
mod public;

#[cfg(target_os = "linux")]
fn main() {
    public::imp::run(tessera_pro_preview::for_capture());
}

#[cfg(not(target_os = "linux"))]
fn main() {}
