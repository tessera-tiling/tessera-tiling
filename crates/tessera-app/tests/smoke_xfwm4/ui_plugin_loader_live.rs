// SPDX-License-Identifier: GPL-3.0-or-later
//! The UI plugin loader (`platform::ui_plugin`).
//!
//! The checks that need the real plugin build `libtessera_ui_plugin_gtk.so` with a nested
//! `cargo build` (`common/ui_plugin.rs`) into the target directory of the running test
//! binary, and are `#[ignore]`d for that reason: `cargo test -- --ignored` (what the live-session harness gates run) runs them.

#![allow(unused_imports)]

use crate::ui_plugin;
use std::ffi::OsString;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tempfile::TempDir;
use tessera_app::platform::UiEnvironment;
use tessera_app::platform::ui_plugin::{
    FileFacts, FileKind, PLUGINS, Privilege, judge, load, loaded, plugin_dir_from, plugin_path,
    register_plugins, verify,
};
use tessera_ui::plugin::redact_home;
use tessera_ui::provider::UiProviderFactory;
use tessera_ui::trust::ProcessTrust;
use tessera_ui::{
    LocationFault, Platform, UiError, UiProbe, UiProviderId, UiRegistry, UiSessionFacts,
    UiUnavailableReason,
};
use tessera_ui_adwaita::AdwProvider;
use tessera_ui_adwaita::platform::loader::{AdwLibrary, LibraryLoader, LoadError};

fn mode(path: &Path, bits: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).expect("chmod");
}

/// A directory only its owner can write to, as a package or a careful user leaves it.
fn trusted_dir() -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    mode(dir.path(), 0o755);
    dir
}

/// Writes `bytes` as the plugin `gtk` of `dir`, readable by everyone and writable by its
/// owner only, whatever the umask of the machine running the tests.
fn install(dir: &Path, bytes: &[u8]) -> PathBuf {
    let path = plugin_path("gtk", dir);
    std::fs::write(&path, bytes).expect("write");
    mode(&path, 0o755);
    path
}

#[test]
#[ignore = "builds the plugin cdylib; runs under cargo test -- --ignored in the live-session harness"]
fn the_real_plugin_loads_and_lists_its_factories() {
    let dir = ui_plugin::dir(env!("CARGO_TARGET_TMPDIR"));
    let factories = load("gtk", dir).expect("the plugin built from this tree loads");
    let ids: Vec<UiProviderId> = factories.iter().map(|factory| factory.id()).collect();
    assert_eq!(ids, [UiProviderId::GTK, UiProviderId::ADWAITA]);

    // A second load of the same file returns the same factories without opening it again.
    let again = load("gtk", dir).expect("second load");
    assert_eq!(again.len(), factories.len());
    let known = loaded();
    assert_eq!(known.len(), 1);
    assert_eq!(known[0].path, plugin_path("gtk", dir));
    assert_eq!(known[0].providers, ids);

    // A plugin's GTK provider serves a session with a display.
    let facts = UiSessionFacts {
        display: Some(":97"),
        ..UiSessionFacts::new(Platform::Linux)
    };
    assert_eq!(factories[0].probe(&facts), UiProbe::Available);
}

/// A plugin built from another revision has this crate's version and compiler but another
/// source fingerprint. The fixture is the real plugin with the fingerprint in its header
/// string overwritten, loaded through the same path as any other library.
#[test]
#[ignore = "builds the plugin cdylib; runs under cargo test -- --ignored in the live-session harness"]
fn a_plugin_built_from_other_sources_is_refused_with_a_mismatch() {
    let built = ui_plugin::dir(env!("CARGO_TARGET_TMPDIR"));
    let own = tessera_ui::plugin::TESSERA_UI_VERSION;
    let (version, fingerprint) = own.split_once('+').expect("`<version>+<fingerprint>`");
    let stale = format!("{version}+{}", "0".repeat(fingerprint.len()));

    let mut bytes = std::fs::read(plugin_path("gtk", built)).expect("read the plugin");
    let needle = own.as_bytes();
    let mut patched = 0;
    let mut at = 0;
    while let Some(found) = bytes[at..]
        .windows(needle.len())
        .position(|window| window == needle)
    {
        bytes[at + found..at + found + needle.len()].copy_from_slice(stale.as_bytes());
        at += found + needle.len();
        patched += 1;
    }
    assert!(patched > 0, "the plugin carries its version string");

    let dir = trusted_dir();
    install(dir.path(), &bytes);
    let Err(UiUnavailableReason::PluginMismatch {
        path,
        expected,
        found,
    }) = load("gtk", dir.path())
    else {
        panic!("a plugin from other sources must be refused as a mismatch");
    };
    assert!(path.ends_with("libtessera_ui_plugin_gtk.so"), "{path}");
    assert_eq!(expected, format!("tessera-ui {own}"));
    assert_eq!(found, format!("tessera-ui {stale}"));
    assert!(
        loaded()
            .iter()
            .all(|plugin| plugin.path != Path::new(&path))
    );
}

#[test]
#[ignore = "builds the plugin cdylib; runs under cargo test -- --ignored in the live-session harness"]
fn the_registry_offers_the_plugin_providers_when_none_is_compiled_in() {
    let dir = ui_plugin::dir(env!("CARGO_TARGET_TMPDIR"));
    let registry = register_plugins(UiRegistry::new(), dir);
    let mut ids = registry.ids();
    ids.sort();
    // Each plugin the loader knows (`PLUGINS`) offers the providers of the library built into
    // `dir`; a plugin the build directory lacks is offered by a stand-in that carries its own
    // id and says so.
    let mut expected = Vec::new();
    for &plugin in PLUGINS {
        if plugin_path(plugin.as_str(), dir).exists() {
            let factories = load(plugin.as_str(), dir).expect("a built plugin loads");
            expected.extend(factories.iter().map(|factory| factory.id()));
        } else {
            expected.push(plugin);
        }
    }
    expected.sort();
    assert_eq!(ids, expected);
}
