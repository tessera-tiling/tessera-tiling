// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::sync::{ConfigKey, SyncClass, class_of, is_synced};

use SyncClass::{Local, Shared};

/// Every named configuration key on `main` with its class. `ConfigKey::Binding`
/// (every shortcut binding key) is checked on its own.
const TABLE: &[(&str, SyncClass)] = &[
    // Settings decoded into `AppConfig`.
    ("window-max-count", Shared),
    ("tiling-enabled", Local),
    ("layouts", Shared),
    ("window-margins", Shared),
    ("smart-window-margins", Shared),
    ("window-margin-size", Shared),
    ("window-minimum-width", Shared),
    ("window-minimum-height", Shared),
    ("floating", Shared),
    ("floating-is-blacklist", Shared),
    ("float-small-windows", Shared),
    ("small-window-size", Shared),
    ("screen-padding-top", Local),
    ("screen-padding-right", Local),
    ("screen-padding-bottom", Local),
    ("screen-padding-left", Local),
    // Preferences.
    ("notify-new-version", Local),
    ("hud-duration-ms", Shared),
    ("window-resize-step", Shared),
    ("mouse-follows-focus", Shared),
    ("focus-follows-mouse", Shared),
    ("mouse-swaps-windows", Shared),
    ("mouse-resizes-windows", Shared),
    ("enables-layout-hud", Shared),
    ("enables-layout-hud-on-space-change", Shared),
    ("enables-window-count-hud", Shared),
    ("debug-layout-info", Local),
    ("restore-layouts-on-launch", Local),
    ("layout-suggestions", Shared),
    ("centered-max-width-percent", Shared),
    ("adaptive-column-min-width-mm", Shared),
    ("independent-layouts-per-output", Local),
    ("active-layout", Local),
    ("new-windows-to-main", Shared),
    ("follow-space-thrown-windows", Shared),
    ("follow-monitor-thrown-windows", Shared),
    ("return-windows-with-monitor", Shared),
    ("disable-padding-on-builtin-display", Local),
    ("hide-menu-bar-icon", Local),
    ("ignore-menu-bar", Local),
    ("language", Shared),
    ("ui-style", Local),
    ("theme", Shared),
    ("accent-follow", Shared),
    ("accent-color", Shared),
    ("notification-style", Shared),
    ("window-decorations", Shared),
    ("overflow-policy", Shared),
    ("overflow-hud-warning", Shared),
    ("per-workspace-layouts", Shared),
    ("mcp-enabled", Local),
    ("mcp-mode", Local),
    ("mcp-allowed-tools", Local),
    ("smart-gaps", Shared),
    ("workspace-auto-back-and-forth", Shared),
    ("window-sessions-launch", Local),
    ("session-shortcuts", Local),
    // Tessera extensions.
    ("tessera-output-layouts", Local),
    ("tessera-workspace-layouts", Local),
    ("workspace-assignments", Shared),
    ("presets", Shared),
    ("profiles", Shared),
    ("sync-local-keys", Local),
];

#[test]
fn every_named_key_has_its_class() {
    for (name, want) in TABLE {
        let key: ConfigKey = name.parse().unwrap_or_else(|_| panic!("{name} is a key"));
        assert_eq!(class_of(&key), *want, "{name}");
    }
}

#[test]
fn the_table_lists_every_key() {
    // Every variant but `Binding` is named in the table, so a new key fails here
    // until its class is listed.
    assert_eq!(TABLE.len() + 1, ConfigKey::ALL.len());
    assert_eq!(class_of(&ConfigKey::Binding), Shared);
}

#[test]
fn a_binding_name_is_not_a_named_key() {
    // Binding keys are an open family (custom commands, `select-<layout>-layout`);
    // the configuration codec maps them to `ConfigKey::Binding`.
    assert!("cycle-layout".parse::<ConfigKey>().is_err());
    assert!("binding".parse::<ConfigKey>().is_err());
}

#[test]
fn unknown_keys_stay_local() {
    assert!(!is_synced(None, &[]));
    assert!("not-a-tessera-key".parse::<ConfigKey>().is_err());
}

#[test]
fn shared_keys_sync_unless_pinned() {
    let margin = ConfigKey::WindowMarginSize;
    assert!(is_synced(Some(margin), &[]));
    assert!(!is_synced(Some(margin), &[margin]));
    assert!(is_synced(Some(ConfigKey::Theme), &[margin]));
}

#[test]
fn pinning_never_makes_a_local_key_sync() {
    assert!(!is_synced(Some(ConfigKey::McpEnabled), &[]));
    assert!(!is_synced(
        Some(ConfigKey::McpEnabled),
        &[ConfigKey::McpEnabled]
    ));
}

#[test]
fn notify_new_version_is_local() {
    let key = "notify-new-version".parse().unwrap();
    assert_eq!(class_of(&key), Local);
    assert!(!is_synced(Some(key), &[]));
}
