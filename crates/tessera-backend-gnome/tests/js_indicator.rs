// SPDX-License-Identifier: GPL-3.0-or-later
//! The panel indicator: executes the shipped `extension.js` under `node` against fake Shell objects
//! (`tests/js/indicator.mjs`): `indicator_publish` draws the daemon's menu with its accelerator
//! hints and thumbnails, a pick reaches only the controller, and the icon ends with the controller.
//! Node is required to run the test.

#![cfg(target_os = "linux")]

use std::path::PathBuf;
use std::process::Command;

#[test]
fn the_indicator_is_drawn_from_the_daemons_menu_and_ends_with_its_controller() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let output = Command::new("node")
        .arg(manifest.join("tests/js/indicator.mjs"))
        .arg(manifest.join("extension/extension.js"))
        .env(
            "TESSERA_PROTOCOL_VERSION",
            tessera_backend_gnome::PROTOCOL_VERSION.to_string(),
        )
        .output()
        .expect("node is required for the GNOME indicator contract test");
    assert!(
        output.status.success(),
        "indicator.mjs failed:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
