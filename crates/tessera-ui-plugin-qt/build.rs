// SPDX-License-Identifier: GPL-3.0-or-later
//! The plugin exports the Qt provider only when `tessera-ui-qt` built it: without Qt 6 that crate
//! is an empty stub, and so is this library. `tessera-ui-qt` says which through the
//! `qt_available` metadata of its `links` key.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(tessera_qt_available)");
    println!("cargo:rerun-if-env-changed=DEP_TESSERA_UI_QT_QT_AVAILABLE");
    if std::env::var_os("DEP_TESSERA_UI_QT_QT_AVAILABLE").is_some() {
        println!("cargo:rustc-cfg=tessera_qt_available");
        name_the_sources();
    }
}

/// Gives the tests and, in a debug build, the library one hash of the workspace sources, so that
/// `tests/exports.rs` refuses a library of other sources. The library holds it as its build id. A
/// release library keeps the id that the linker makes.
fn name_the_sources() {
    let package = std::env::var("CARGO_MANIFEST_DIR").expect("the package directory");
    let workspace = Path::new(&package).ancestors().nth(2);
    let workspace = workspace.expect("the package is in crates/ of the workspace");
    let mut hasher = DefaultHasher::new();
    // All crates: a list of the ones the library links could miss a new dependency.
    for source in ["Cargo.lock", "Cargo.toml", "crates"] {
        let source = workspace.join(source);
        println!("cargo:rerun-if-changed={}", source.display());
        hash(&source, &mut hasher).expect("read the sources");
    }
    let sources = format!("{:016x}", hasher.finish());
    println!("cargo:rustc-env=TESSERA_PLUGIN_SOURCES={sources}");
    if std::env::var("PROFILE").is_ok_and(|profile| profile == "debug") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,--build-id=0x{sources}");
    }
}

/// Adds the name and the content of the file or directory `path`, without the hidden entries of a
/// directory: those are files of local tools, never sources.
fn hash(path: &Path, hasher: &mut DefaultHasher) -> std::io::Result<()> {
    path.file_name().hash(hasher);
    if !path.is_dir() {
        std::fs::read(path)?.hash(hasher);
        return Ok(());
    }
    let entries = std::fs::read_dir(path)?.map(|entry| Ok(entry?.path()));
    let mut entries = entries.collect::<std::io::Result<Vec<_>>>()?;
    entries.retain(|entry| {
        let name = entry.file_name().unwrap_or_default();
        !name.as_encoded_bytes().starts_with(b".")
    });
    entries.sort();
    entries.len().hash(hasher);
    entries.iter().try_for_each(|entry| hash(entry, hasher))
}
