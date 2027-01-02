// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences manifest is a view over the shipped catalog.
//!
//! `message_ids()` is derived from the catalog, so these tests pin that
//! derivation and keep every static list inside it: a new id is either
//! catalogued and rendered or caught.

use std::collections::BTreeSet;

use tessera_i18n::manifest::{catalog_ids, catalog_ids_with_prefix};
use tessera_ui::preferences::{COMMAND_IDS, PARAMETERIZED_COMMAND_IDS};
use tessera_ui::{LAYOUT_ENTRIES, NumericField, ShortcutAction, ShortcutActionExt, message_ids};

/// Every `ui-*` and `error-ui-*` id the catalog defines.
fn catalog_ui_ids() -> BTreeSet<&'static str> {
    catalog_ids()
        .iter()
        .filter(|id| id.starts_with("ui-") || id.starts_with("error-ui-"))
        .map(String::as_str)
        .collect()
}

#[test]
fn message_ids_mirrors_every_ui_catalog_id_exactly_once() {
    let manifest = message_ids();

    assert_eq!(
        manifest.iter().copied().collect::<BTreeSet<_>>(),
        catalog_ui_ids(),
        "message_ids() must contain exactly the catalog's ui-* and error-ui-* ids"
    );
    assert_eq!(
        manifest.len(),
        manifest.iter().collect::<BTreeSet<_>>().len(),
        "message_ids() must not repeat an id"
    );
}

#[test]
fn message_ids_covers_the_ids_the_hand_written_lists_omitted() {
    let manifest: BTreeSet<&str> = message_ids().into_iter().collect();

    assert!(manifest.contains("ui-action-scope-output-named"));
    // The whole tray family, as the catalog defines it: a new tray entry that
    // forgets its id shows up here.
    let tray_ids = catalog_ids_with_prefix("ui-tray-");
    assert!(!tray_ids.is_empty(), "the catalog defines the tray family");
    for id in tray_ids {
        assert!(
            manifest.contains(id),
            "tray id {id} missing from message_ids()"
        );
    }
}

#[test]
fn every_static_id_list_is_inside_the_derived_manifest() {
    let manifest: BTreeSet<&str> = message_ids().into_iter().collect();

    let lists: [(&str, Vec<&str>); 4] = [
        (
            "LAYOUT_ENTRIES",
            LAYOUT_ENTRIES.iter().map(|e| e.message.as_str()).collect(),
        ),
        (
            "ShortcutAction::ALL",
            ShortcutAction::ALL
                .iter()
                .map(|a| a.message_id().as_str())
                .collect(),
        ),
        (
            "COMMAND_IDS",
            COMMAND_IDS.iter().map(|m| m.as_str()).collect(),
        ),
        (
            "NumericField::ALL",
            NumericField::ALL
                .iter()
                .flat_map(|field| [field.label_id().as_str(), field.error_message().as_str()])
                .collect(),
        ),
    ];

    for (name, ids) in lists {
        for id in ids {
            assert!(
                manifest.contains(id),
                "{name} id {id} is missing from the derived message_ids()"
            );
        }
    }
}

#[test]
fn command_ids_exist_in_the_catalog() {
    for ids in [COMMAND_IDS, PARAMETERIZED_COMMAND_IDS] {
        let missing: Vec<_> = ids
            .iter()
            .map(|id| id.as_str())
            .filter(|id| !catalog_ids().contains(*id))
            .collect();
        assert!(missing.is_empty(), "missing command ids: {missing:?}");
    }
}
