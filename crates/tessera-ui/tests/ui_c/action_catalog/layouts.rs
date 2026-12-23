// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout part of the action catalog: one entry per layout of the core, one action
//! per entry and a label in every shipped locale.

use std::collections::HashSet;

use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::{
    LAYOUT_ENTRIES, PreferencesChange, action_request, layout_display_names, layout_label,
};

use super::{ALL_LAYOUT_IDS, test_model};

#[test]
fn layout_catalog_covers_every_core_layout_id() {
    assert_eq!(
        LAYOUT_ENTRIES.len(),
        ALL_LAYOUT_IDS.len(),
        "catalog must contain every core layout"
    );

    let catalog_ids: HashSet<LayoutId> = LAYOUT_ENTRIES.iter().map(|entry| entry.id).collect();
    for id in ALL_LAYOUT_IDS {
        assert!(
            catalog_ids.contains(&id),
            "missing layout {id:?} in LAYOUT_ENTRIES"
        );
    }

    let mut seen_actions = HashSet::new();
    let mut seen_messages = HashSet::new();
    for entry in LAYOUT_ENTRIES {
        assert!(
            entry.action.starts_with("layout-"),
            "action {} must start with layout-",
            entry.action
        );
        assert!(
            entry.message.as_str().starts_with("ui-layout-"),
            "message_id {} must start with ui-layout-",
            entry.message.as_str()
        );
        assert!(
            seen_actions.insert(entry.action),
            "duplicate layout action {}",
            entry.action
        );
        assert!(
            seen_messages.insert(entry.message),
            "duplicate layout message {}",
            entry.message.as_str()
        );
    }
}

#[test]
fn layout_action_ids_map_to_select_layout_change() {
    let model = test_model(vec!["DP-1"]);

    for entry in LAYOUT_ENTRIES {
        let change = action_request(entry.action, &model);
        assert_eq!(
            change,
            Some(PreferencesChange::SelectLayout(entry.id)),
            "action {} should map to SelectLayout({:?})",
            entry.action,
            entry.id
        );
    }
}

#[test]
fn layout_labels_are_localized_in_all_supported_locales() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let names = layout_display_names(&localizer);
        assert_eq!(names.len(), LAYOUT_ENTRIES.len());

        for (id, label) in names {
            assert!(!label.trim().is_empty());
            assert_eq!(label, layout_label(id, &localizer));
        }
    }
}
