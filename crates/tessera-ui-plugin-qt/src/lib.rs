// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt 6 / Kirigami UI provider as a run-time plugin.
//!
//! Built as `libtessera_ui_plugin_qt.so`, it exports the entry function of `tessera_ui::plugin`;
//! `tessera-app` loads it from the plugin directory on a Plasma (or `TESSERA_UI=qt`) session and
//! registers the factory it carries. The `tessera` binary compiles no Qt in, so this library is
//! the only Qt code in its process.
//!
//! It lives in its own crate because only plugin libraries are `cdylib`, and Cargo builds every
//! crate type of a dependency (rust-lang/cargo#11232): a `cdylib` in `tessera-ui-qt` would link a
//! Qt shared object in every build that depends on the provider, such as its own tests. No crate
//! depends on this one, so it is a `cdylib` only.
//!
//! The plugin sets no `#[global_allocator]`: the host's is the process's.
//!
//! The library is empty off Linux and when `tessera-ui-qt` is the stub built without Qt 6.

#![cfg(all(target_os = "linux", tessera_qt_available))]
#![deny(unsafe_code)]

tessera_ui::export_ui_plugin!(tessera_ui_qt::QtProvider);

#[cfg(test)]
mod tests {
    use tessera_ui::UiProviderId;
    use tessera_ui::plugin::{
        ENTRY_SYMBOL, EntryFn, LANGUAGE_SYMBOL, SetLanguageFn, ValidatedPlugin,
    };

    #[allow(unsafe_code)]
    #[test]
    fn the_qt_plugin_exports_a_valid_header() {
        assert_eq!(ENTRY_SYMBOL, b"tessera_ui_plugin\0");
        let entry: EntryFn = super::tessera_ui_plugin;
        // SAFETY: the pointer comes from this crate's own entry function.
        let plugin = unsafe { ValidatedPlugin::validate(entry(), "in-process") }
            .expect("the plugin's header matches its own build");
        let ids: Vec<UiProviderId> = plugin.factories().iter().map(|f| f.id()).collect();
        assert_eq!(ids, [UiProviderId::QT]);
    }

    #[test]
    fn the_qt_plugin_exports_the_language_function() {
        assert_eq!(LANGUAGE_SYMBOL, b"tessera_ui_plugin_set_language\0");
        let _: SetLanguageFn = super::tessera_ui_plugin_set_language;
    }
}
