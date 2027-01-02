// SPDX-License-Identifier: Elastic-2.0
//! The WinUI 3 preferences preview with the Pro pages; a no-op off Windows.

#[cfg(windows)]
#[path = "../../../tessera-ui-windows/examples/preferences_preview.rs"]
#[allow(dead_code)]
mod public;

#[cfg(windows)]
fn main() {
    public::imp::main(tessera_pro_preview::for_capture());
}

#[cfg(not(windows))]
fn main() {}
