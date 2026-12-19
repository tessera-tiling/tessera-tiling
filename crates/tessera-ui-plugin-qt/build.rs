// SPDX-License-Identifier: GPL-3.0-or-later
//! The plugin exports the Qt provider only when `tessera-ui-qt` built it: without Qt 6 that crate
//! is an empty stub, and so is this library. `tessera-ui-qt` says which through the
//! `qt_available` metadata of its `links` key.

fn main() {
    println!("cargo:rustc-check-cfg=cfg(tessera_qt_available)");
    println!("cargo:rerun-if-env-changed=DEP_TESSERA_UI_QT_QT_AVAILABLE");
    if std::env::var_os("DEP_TESSERA_UI_QT_QT_AVAILABLE").is_some() {
        println!("cargo:rustc-cfg=tessera_qt_available");
    }
}
