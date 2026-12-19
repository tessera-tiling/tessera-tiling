// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK 4 and libadwaita UI providers as one run-time plugin.
//!
//! Built as `libtessera_ui_plugin_gtk.so`, it exports the entry function of
//! `tessera_ui::plugin`; `tessera-app` loads it from the plugin directory and registers the
//! two factories it carries. The `tessera` binary compiles no GTK provider in, so this
//! library is the only GTK code in its process.
//!
//! It lives in its own crate because one library carries two providers, neither of which may
//! depend on the other, and because Cargo builds every crate type of a dependency
//! (rust-lang/cargo#11232): a `cdylib` in a provider crate would link a GTK shared object in
//! every build that depends on it, such as the `tessera-app` tests. No crate depends on this
//! one, so it is a `cdylib` only.
//!
//! The plugin sets no `#[global_allocator]`: the host's is the process's (a header of this
//! build is the only contract, so both sides use the same allocator code anyway).

#![cfg(target_os = "linux")]
#![deny(unsafe_code)]

tessera_ui::export_ui_plugin!(
    tessera_ui_gtk::GtkProvider,
    tessera_ui_adwaita::AdwProvider::SYSTEM
);

#[cfg(test)]
mod tests {
    use tessera_ui::UiProviderId;
    use tessera_ui::plugin::{ENTRY_SYMBOL, EntryFn, ValidatedPlugin};

    #[allow(unsafe_code)]
    #[test]
    fn the_gtk_plugin_exports_a_valid_header() {
        assert_eq!(ENTRY_SYMBOL, b"tessera_ui_plugin\0");
        let entry: EntryFn = super::tessera_ui_plugin;
        // SAFETY: the pointer comes from this crate's own entry function.
        let plugin = unsafe { ValidatedPlugin::validate(entry(), "in-process") }
            .expect("the plugin's header matches its own build");
        let ids: Vec<UiProviderId> = plugin.factories().iter().map(|f| f.id()).collect();
        assert_eq!(ids, [UiProviderId::GTK, UiProviderId::ADWAITA]);
    }
}
