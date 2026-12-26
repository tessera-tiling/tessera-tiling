// SPDX-License-Identifier: Elastic-2.0
use std::{env, path::PathBuf};

use tessera_app_build_support::windows_resources;

/// Relative path from this crate to `crates/tessera-app`, which owns the icon, the Windows
/// manifest and the WinUI 3 runtime lock.
const APP_RELATIVE: &str = "../../tessera-app";

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    windows_resources::embed(&manifest_dir.join(APP_RELATIVE));
}
