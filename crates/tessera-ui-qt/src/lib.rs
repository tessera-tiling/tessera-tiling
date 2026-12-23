// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt 6 / Kirigami UI provider: the preferences window and the HUD
//! drawn in QML, behind the toolkit-neutral contract of `tessera-ui`.
//!
//! The provider is a plain library. The run-time plugin `libtessera_ui_plugin_qt.so`, which
//! exports it over the entry function of `tessera_ui::plugin`, is the `tessera-ui-plugin-qt`
//! crate; the application loads it from the plugin directory on a Plasma (or `TESSERA_UI=qt`)
//! session. The binary links no Qt.
//!
//! The crate is empty off Linux: Qt is the Plasma desktop's toolkit and nothing here builds
//! on Windows or macOS.

#![cfg(all(target_os = "linux", tessera_qt_available))]
#![deny(unsafe_code)]
#![recursion_limit = "256"]

extern crate self as tessera_ui_qt;

pub mod announce;
pub mod hud;
pub mod palette;
mod panel;
pub mod peers;
pub mod platform;
pub mod preferences;
pub mod profile;
pub mod provider;
pub mod runtime;
pub use provider::QtProvider;
pub use runtime::QtRuntime;

/// Registers the QML module and the cxx-qt types with Qt; idempotent. Called before the
/// first QML file loads.
pub fn init() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        cxx_qt::init_crate!(cxx_qt_lib);
        // cxx-qt-build names the crate initializer after the package, not the library.
        cxx_qt::init_crate!(tessera_ui_qt);
        cxx_qt::init_qml_module!("app.tesseratiling.tessera");
    });
}
