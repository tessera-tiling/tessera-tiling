// SPDX-License-Identifier: GPL-3.0-or-later
//! The actions the catalog names and the change each one requests: the order of the
//! names, what a request maps to and what it refuses.

use std::collections::HashSet;

use tessera_ui::{
    ArrangementChoice, LAYOUT_ENTRIES, PreferencesChange, ScopeChoice, action_names,
    action_request, is_command_action,
};

use super::test_model;

#[test]
fn action_names_catalog_structure_and_order() {
    let model = test_model(vec!["DP-1", "HDMI-1"]);
    let names = action_names(&model);

    // Expected order:
    // 1. one action per layout
    // 2. 4 preference-backed tiling actions (toggles are commands, not listed)
    // 3. scope-all-outputs
    // 4. scope-output-0, scope-output-1
    // 5. arrangement-shared, arrangement-independent
    // 6. preferences
    let expected_count = LAYOUT_ENTRIES.len() + 4 + 1 + 2 + 2 + 1;
    assert_eq!(names.len(), expected_count);

    let unique: HashSet<&str> = names.iter().map(String::as_str).collect();
    assert_eq!(unique.len(), names.len(), "all action names must be unique");

    // Layout actions come first in catalog order
    for (i, entry) in LAYOUT_ENTRIES.iter().enumerate() {
        assert_eq!(names[i], entry.action);
    }

    // Tiling commands follow
    let tiling_offset = LAYOUT_ENTRIES.len();
    let expected_tiling = [
        "cycle-layout",
        "cycle-layout-backward",
        "focus-main",
        "swap-cw",
    ];
    for (i, &action) in expected_tiling.iter().enumerate() {
        assert_eq!(names[tiling_offset + i], action);
    }
    assert!(!names.iter().any(|name| is_command_action(name)));

    // Scope and arrangement follow
    assert_eq!(names[tiling_offset + 4], "scope-all-outputs");
    assert_eq!(names[tiling_offset + 5], "scope-output-0");
    assert_eq!(names[tiling_offset + 6], "scope-output-1");
    assert_eq!(names[tiling_offset + 7], "arrangement-shared");
    assert_eq!(names[tiling_offset + 8], "arrangement-independent");
    assert_eq!(names[tiling_offset + 9], "preferences");
}

#[test]
fn action_request_tiling_commands() {
    let model = test_model(vec![]);

    let test_cases = [
        (
            "cycle-layout",
            PreferencesChange::CycleLayout { forward: true },
        ),
        (
            "cycle-layout-backward",
            PreferencesChange::CycleLayout { forward: false },
        ),
        ("focus-main", PreferencesChange::FocusMain),
        ("swap-cw", PreferencesChange::SwapFocused),
        ("preferences", PreferencesChange::OpenPreferences),
    ];
    // Toggles are commands dispatched by the action registry, not changes.
    assert_eq!(action_request("toggle-tiling", &model), None);
    assert_eq!(action_request("toggle-float", &model), None);

    for (name, expected) in test_cases {
        assert_eq!(action_request(name, &model), Some(expected), "{name}");
    }
}

#[test]
fn action_request_scope_and_arrangement() {
    let model = test_model(vec!["DP-1", "HDMI-1"]);

    assert_eq!(
        action_request("scope-all-outputs", &model),
        Some(PreferencesChange::SelectScope(ScopeChoice::AllOutputs))
    );
    assert_eq!(
        action_request("scope-output-0", &model),
        Some(PreferencesChange::SelectScope(ScopeChoice::Output(
            "DP-1".to_owned()
        )))
    );
    assert_eq!(
        action_request("scope-output-1", &model),
        Some(PreferencesChange::SelectScope(ScopeChoice::Output(
            "HDMI-1".to_owned()
        )))
    );
    assert_eq!(action_request("scope-output-2", &model), None);
    assert_eq!(action_request("scope-output-999", &model), None);
    assert_eq!(action_request("scope-output-invalid", &model), None);
    assert_eq!(action_request("scope-output-", &model), None);
    assert_eq!(action_request("scope-output-+0", &model), None);
    assert_eq!(action_request("scope-output-00", &model), None);

    assert_eq!(
        action_request("arrangement-shared", &model),
        Some(PreferencesChange::SetArrangement(ArrangementChoice::Shared))
    );
    assert_eq!(
        action_request("arrangement-independent", &model),
        Some(PreferencesChange::SetArrangement(
            ArrangementChoice::IndependentPerOutput
        ))
    );
}

#[test]
fn action_request_rejects_unknown_and_malformed() {
    let model = test_model(vec!["DP-1"]);

    assert_eq!(action_request("", &model), None);
    assert_eq!(action_request("unknown-action", &model), None);
    assert_eq!(action_request("layout-unknown", &model), None);
    assert_eq!(action_request("tile-all", &model), None);
    assert_eq!(action_request("scope-output", &model), None);
    assert_eq!(action_request("scope-output--1", &model), None);
    assert_eq!(action_request("preferences-window", &model), None);
}

#[test]
fn runtime_language_action_is_owned_by_the_ui_not_the_tiling_registry() {
    // `app.set-language` takes a locale parameter and changes no tiling
    // state, so it must never be translated into a core `Command` nor be
    // registered as a parameterless command action that would shadow it.
    let id = tessera_ui::SET_LANGUAGE_ACTION;
    assert_eq!(id, "set-language");
    assert_eq!(tessera_core::actions::action_command(id), None);
    assert!(
        !tessera_core::actions::action_ids()
            .iter()
            .any(|known| known == id)
    );
    assert_eq!(tessera_ui::command_message_id(id), None);
}
