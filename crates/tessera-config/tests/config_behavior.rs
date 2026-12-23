// SPDX-License-Identifier: GPL-3.0-or-later
//! Tier 3 configuration behavior suites (bindings, persistence, preferences, projection, schema,
//! licence file, window rules, and workspaces).

mod support;

#[path = "bindings/main.rs"]
mod bindings;
mod first_frames;
#[path = "persistence/main.rs"]
mod persistence;
#[path = "preferences/main.rs"]
mod preferences;
#[path = "projection/main.rs"]
mod projection;
#[path = "schema/main.rs"]
mod schema;
#[path = "sync_projection/main.rs"]
mod sync_projection;
#[path = "windows_rules/main.rs"]
mod windows_rules;
#[path = "workspaces/main.rs"]
mod workspaces;

/// Search has a different domain (controls, including actions). Its comparison
/// belongs to the UI crate. The CLI checks the rendered diff of each stored key.
#[test]
fn key_lists_cover_the_registry() {
    use std::collections::BTreeSet;
    use tessera_config::{KNOWN_KEYS, PREFERENCE_KEYS, schema::user_settings};

    let settings: BTreeSet<_> = user_settings().map(|entry| entry.key).collect();
    let decoded: BTreeSet<_> = KNOWN_KEYS
        .into_iter()
        .chain(PREFERENCE_KEYS)
        .filter(|key| *key != "layouts")
        .collect();
    assert_eq!(settings, decoded, "decoded and preference keys");
    assert_eq!(settings.len(), user_settings().count(), "duplicate setting");

    // The two local comparisons are linked directly so deleting one fails to build.
    sync_projection::every_user_setting_has_a_sync_key();
    schema::example::the_example_configuration_shows_every_user_setting();
}
