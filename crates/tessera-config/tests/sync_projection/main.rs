// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests: the Shared-key projection of a configuration for folder
//! sync, the `shared.yml` codec, and the apply of an imported key set.

use std::collections::BTreeMap;

use tessera_config::persistence::{SaveRequest, save_with};
use tessera_config::sync::{apply_shared, decode_shared, encode_shared, shared_keys};
use tessera_config::{AppConfig, RawValue, load_config};

use crate::support::TempConfig;

const LOCAL_FILE: &str = "\
# my margins
window-margin-size: 8
window-max-count: 5
theme: dark
mcp-enabled: false
tessera-output-layouts:
  HDMI-1: tall
mod1: [alt]
my-own-key: kept
";

fn string(text: &str) -> RawValue {
    RawValue::String(text.to_owned())
}

#[test]
fn the_projection_holds_shared_keys_only() {
    let file = TempConfig::with(LOCAL_FILE);
    let (config, _) = file.load();

    let shared = shared_keys(&file.path, &config).unwrap();

    assert_eq!(
        shared.get("window-margin-size"),
        Some(&RawValue::Integer(8))
    );
    assert_eq!(shared.get("theme"), Some(&string("dark")));
    assert!(shared.contains_key("mod1"), "binding keys are Shared");
    for local in ["mcp-enabled", "tessera-output-layouts", "my-own-key"] {
        assert!(!shared.contains_key(local), "{local} is Local");
    }
}

#[test]
fn pinned_keys_are_not_projected_and_load_without_a_diagnostic() {
    let file = TempConfig::with(&format!(
        "{LOCAL_FILE}sync-local-keys: [window-margin-size]\n"
    ));
    let (config, diagnostics) = file.load();

    let shared = shared_keys(&file.path, &config).unwrap();

    let about_pins = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.field.as_deref() == Some("sync-local-keys"));
    assert_eq!(about_pins.count(), 0, "{diagnostics:?}");
    assert!(!shared.contains_key("window-margin-size"));
    assert!(!shared.contains_key("sync-local-keys"));
    assert_eq!(shared.get("theme"), Some(&string("dark")));
}

#[test]
fn shared_yml_round_trips_and_drops_local_keys_on_decode() {
    let file = TempConfig::with(LOCAL_FILE);
    let (config, _) = file.load();
    let shared = shared_keys(&file.path, &config).unwrap();

    let text = encode_shared(&shared).unwrap();

    assert_eq!(decode_shared(&text, &file.path).unwrap(), shared);
    let hostile = format!("{text}mcp-enabled: true\nmy-own-key: remote\n");
    assert_eq!(decode_shared(&hostile, &file.path).unwrap(), shared);
}

#[test]
fn an_import_keeps_comments_unknown_and_local_keys_in_one_save() {
    let original = format!("{LOCAL_FILE}sync-local-keys: [theme]\n");
    let file = TempConfig::with(&original);
    let (config, _) = file.load();
    let changes = BTreeMap::from([
        ("window-margin-size".to_owned(), Some(RawValue::Integer(12))),
        ("window-max-count".to_owned(), None),
        ("theme".to_owned(), Some(string("light"))),
        ("mcp-enabled".to_owned(), Some(RawValue::Bool(true))),
        ("my-own-key".to_owned(), Some(string("remote"))),
        ("sync-local-keys".to_owned(), None),
    ]);

    let merged = apply_shared(&file.path, &config, &changes).unwrap();
    let request = SaveRequest::new(Some(&original), &|_| Ok(()));
    save_with(&file.path, &merged, &request).unwrap();

    let text = file.text();
    assert!(text.contains("# my margins"), "{text}");
    assert!(text.contains("my-own-key: kept"), "{text}");
    let (saved, _) = load_config(&file.path).unwrap();
    assert_eq!(saved.window_margin_size, 12);
    assert_eq!(
        saved.window_max_count,
        AppConfig::default().window_max_count
    );
    let raw = &saved.extra;
    assert_eq!(
        raw.get("theme"),
        Some(&string("dark")),
        "pinned theme stays"
    );
    assert_eq!(raw.get("mcp-enabled"), Some(&RawValue::Bool(false)));
    assert_eq!(
        raw.get("sync-local-keys"),
        config.extra.get("sync-local-keys")
    );
}

/// A setting without a sync key counts as unknown, so it would stay on this machine unnoticed.
#[test]
pub(super) fn every_user_setting_has_a_sync_key() {
    let unclassified: Vec<&str> = tessera_config::schema::user_settings()
        .map(|entry| entry.key)
        .filter(|key| key.parse::<tessera_core::sync::ConfigKey>().is_err())
        .collect();
    assert_eq!(unclassified, [""; 0]);
}

/// A few nested anchors stand for a value of billions of parts. What Tessera writes has none,
/// also for a text that looks like one.
#[test]
fn a_shared_file_with_an_anchor_is_refused_before_it_is_expanded() {
    let path = std::path::Path::new("shared.yml");
    let mut text = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
    for at in 1..12 {
        let before = format!("*a{}, ", at - 1).repeat(10);
        text += &format!("a{at}: &a{at} [{before}]\n");
    }
    for refused in [text.as_str(), "theme: &t dark\n", "theme: *t\n"] {
        assert!(decode_shared(refused, path).is_err(), "{refused}");
    }
    let keys = ["&t dark", "*t", "<<", "a &b *c"].map(|text| RawValue::String(text.to_owned()));
    for value in keys {
        let shared = std::collections::BTreeMap::from([("theme".to_owned(), value)]);
        let written = encode_shared(&shared).unwrap();
        assert_eq!(decode_shared(&written, path).unwrap(), shared, "{written}");
    }
}

/// A shortcut names a layout in free text. One that no synced script can have stays on its computer,
/// also when an earlier version took it.
#[test]
fn a_shortcut_for_a_name_with_a_path_in_it_is_not_shared() {
    let shortcuts = |names: &[&str]| -> String {
        let line = |name: &&str| format!("'select-{name}-layout': {{ mod: mod1, key: u }}\n");
        names.iter().map(line).collect()
    };
    let [shared, kept_back] = [
        &["grid", "wide", "a?b", "a:b", "Grade 2"][..],
        &["x/../y", r"x\..\y", "..", ".hidden", "a/b"][..],
    ];
    let file = TempConfig::with(&(shortcuts(shared) + &shortcuts(kept_back)));
    let (config, _) = file.load();
    let ours = shared_keys(&file.path, &config).unwrap();
    let theirs = decode_shared(&(shortcuts(shared) + &shortcuts(kept_back)), &file.path).unwrap();
    for keys in [ours, theirs] {
        for name in shared {
            assert!(
                keys.contains_key(&format!("select-{name}-layout")),
                "{name}"
            );
        }
        for name in kept_back {
            assert!(
                !keys.contains_key(&format!("select-{name}-layout")),
                "{name}"
            );
        }
    }
}
