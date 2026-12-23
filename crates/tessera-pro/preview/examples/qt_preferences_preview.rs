// SPDX-License-Identifier: Elastic-2.0
//! The Qt preferences preview with the Pro pages; a no-op off Linux or without Qt 6.

#[cfg(all(target_os = "linux", tessera_qt_available))]
#[path = "../../../tessera-ui-qt/examples/preferences_preview.rs"]
#[allow(dead_code)]
mod public;

#[cfg(all(target_os = "linux", tessera_qt_available))]
fn main() {
    public::imp::main(tessera_pro_preview::for_capture());
}

#[cfg(not(all(target_os = "linux", tessera_qt_available)))]
fn main() {}
