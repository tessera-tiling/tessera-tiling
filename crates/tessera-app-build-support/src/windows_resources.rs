// SPDX-License-Identifier: GPL-3.0-or-later
//! Embeds the icon, the versioned `data/tessera.manifest` and the VERSIONINFO of
//! `crates/tessera-app` into the Windows executables of the package whose build script calls
//! [`embed`], and stages the pinned WinUI 3 runtime beside them.

use std::path::{Path, PathBuf};
use std::{env, fs};

use crate::winui_runtime;

/// Relative path from `crates/tessera-app` to the application icon.
const ICON_RELATIVE: &str = "../tessera-ui/assets/icons/tessera.ico";

/// Relative path from `crates/tessera-app` to the Windows application manifest.
const MANIFEST_RELATIVE: &str = "data/tessera.manifest";

/// Runs inside a build script: prints the `rerun-if` lines and, when the target is Windows,
/// links the resources into every binary of the calling package. `app_dir` is the directory of
/// `crates/tessera-app`. Panics on failure, as a build script does.
pub fn embed(app_dir: &Path) {
    let icon = app_dir.join(ICON_RELATIVE);
    let manifest_source = app_dir.join(MANIFEST_RELATIVE);
    println!("cargo:rerun-if-changed={}", icon.display());
    println!("cargo:rerun-if-changed={}", manifest_source.display());
    println!(
        "cargo:rerun-if-changed={}",
        app_dir.join(winui_runtime::RUNTIME_LOCK_RELATIVE).display()
    );
    println!("cargo:rerun-if-env-changed=RUNTIME_NUPKG");
    println!("cargo:rerun-if-env-changed=RUNTIME_CACHE");
    if env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let manifest = fs::read_to_string(&manifest_source).expect("read the Windows manifest");
    // windows-reactor treats the executable as self-contained only when its manifest says so.
    assert!(
        manifest.contains("<description>windows-reactor-self-contained</description>"),
        "data/tessera.manifest lost the self-contained runtime marker"
    );
    // FILEVERSION/PRODUCTVERSION and the FileVersion/ProductVersion strings come from CARGO_PKG_VERSION.
    let package_version = env::var("CARGO_PKG_VERSION").expect("package version");
    let assembly_version = format!(
        "{}.0",
        package_version
            .split(['-', '+'])
            .next()
            .expect("package version has a numeric core")
    );
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("output directory"));
    let manifest_path = out_dir.join("tessera.manifest");
    fs::write(
        &manifest_path,
        manifest.replace("@CARGO_PKG_VERSION@", &assembly_version),
    )
    .expect("write the versioned Windows manifest");
    winresource::WindowsResource::new()
        .set_icon(icon.to_str().expect("icon path is UTF-8"))
        .set_manifest_file(manifest_path.to_str().expect("manifest path is UTF-8"))
        .set("ProductName", "Tessera")
        .set("FileDescription", "Tessera")
        .compile()
        .expect("embed the Windows icon, manifest and version resources");
    winui_runtime::stage_for_cargo(app_dir, &out_dir)
        .expect("stage the pinned WinUI 3 runtime beside the Windows executables");
}
