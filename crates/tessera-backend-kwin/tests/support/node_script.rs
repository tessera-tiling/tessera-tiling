// SPDX-License-Identifier: GPL-3.0-or-later
//! Runs a `tests/js` harness under `node` against the script this build ships, byte for byte
//! (`package::main_js`), with the wire values of `protocol.rs` as the harness's expectations.
//! Included with `#[path]` by the binaries that drive the Node harnesses.

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;
use tessera_backend_kwin::package::main_js;
use tessera_backend_kwin::protocol::{
    BUS_NAME, HELLO_BACKOFF_MAX_MS, HELLO_BACKOFF_MIN_MS, INTERFACE, LIVENESS_MS, OBJECT_PATH,
    PROTOCOL_VERSION,
};

/// The crate directory at run time: Nextest remaps it to the guest checkout, so a
/// relocated replay reads the guest fixtures instead of the build host path.
pub fn manifest_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR")
            .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_string()),
    )
}

/// A `node` command for a harness; the shipped script lives in `_script` until it is dropped.
pub struct Harness {
    pub command: Command,
    _script: TempDir,
}

pub fn harness(js: &Path) -> Harness {
    harness_of(js, main_js(), PROTOCOL_VERSION)
}

/// [`harness`] for another script, which the fake daemon answers with `version`.
pub fn harness_of(js: &Path, main_js: &[u8], version: u32) -> Harness {
    let dir = tempfile::tempdir().expect("a directory for the shipped script");
    let script = dir.path().join("main.js");
    std::fs::write(&script, main_js).expect("the script is written");
    let mut command = Command::new("node");
    command
        .arg(js)
        .env("TESSERA_MAIN_JS", &script)
        .env("TESSERA_PROTOCOL_VERSION", version.to_string())
        .env("TESSERA_LIVENESS_MS", LIVENESS_MS.to_string())
        .env(
            "TESSERA_HELLO_BACKOFF_MIN_MS",
            HELLO_BACKOFF_MIN_MS.to_string(),
        )
        .env(
            "TESSERA_HELLO_BACKOFF_MAX_MS",
            HELLO_BACKOFF_MAX_MS.to_string(),
        )
        .env("TESSERA_BUS_NAME", BUS_NAME)
        .env("TESSERA_OBJECT_PATH", OBJECT_PATH)
        .env("TESSERA_INTERFACE", INTERFACE);
    Harness {
        command,
        _script: dir,
    }
}
