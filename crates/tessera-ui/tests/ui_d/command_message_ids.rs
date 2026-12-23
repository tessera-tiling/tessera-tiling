// SPDX-License-Identifier: GPL-3.0-or-later
//! Golden pin of the catalog message ids of the core action table.
//!
//! The pairs are the ones the table carried before the ids moved to the
//! presentation crate. The app tests compare the mapping with
//! itself, so this file is the only check that the names did not change.

use std::collections::BTreeMap;

use tessera_core::actions::ids;
use tessera_ui::command_message_id;

/// The id-to-message pairs of the pre-move action table.
const GOLDEN: [(&str, &str); 31] = [
    (ids::CYCLE_LAYOUT, "ui-command-cycle-layout"),
    (
        ids::CYCLE_LAYOUT_BACKWARD,
        "ui-command-cycle-layout-backward",
    ),
    (ids::SHRINK_MAIN, "ui-command-shrink-main"),
    (ids::EXPAND_MAIN, "ui-command-expand-main"),
    (ids::INCREASE_MAIN, "ui-command-increase-main"),
    (ids::DECREASE_MAIN, "ui-command-decrease-main"),
    (ids::FOCUS_CW, "ui-command-focus-cw"),
    (ids::FOCUS_CCW, "ui-command-focus-ccw"),
    (ids::SWAP_CW, "ui-command-swap-cw"),
    (ids::SWAP_CCW, "ui-command-swap-ccw"),
    (ids::FOCUS_MAIN, "ui-command-focus-main"),
    (ids::SWAP_MAIN, "ui-command-swap-main"),
    (ids::FOCUS_SCREEN_CW, "ui-command-focus-screen-cw"),
    (ids::FOCUS_SCREEN_CCW, "ui-command-focus-screen-ccw"),
    (ids::SWAP_SCREEN_CW, "ui-command-swap-screen-cw"),
    (ids::SWAP_SCREEN_CCW, "ui-command-swap-screen-ccw"),
    (ids::THROW_SPACE_LEFT, "ui-command-throw-space-left"),
    (ids::THROW_SPACE_RIGHT, "ui-command-throw-space-right"),
    (ids::TOGGLE_FLOAT, "ui-command-toggle-float"),
    (ids::TOGGLE_STICKY, "ui-command-toggle-sticky"),
    (ids::TOGGLE_TILING, "ui-command-toggle-tiling"),
    (ids::ENABLE_TILING, "ui-command-enable-tiling"),
    (ids::DISABLE_TILING, "ui-command-disable-tiling"),
    (ids::REEVALUATE_WINDOWS, "ui-command-reevaluate-windows"),
    (ids::SHOW_SHORTCUTS, "ui-command-show-shortcuts"),
    (
        ids::RESTORE_WINDOW_POSITIONS,
        "ui-command-restore-window-positions",
    ),
    (
        ids::DISPLAY_CURRENT_LAYOUT,
        "ui-command-display-current-layout",
    ),
    (
        ids::TOGGLE_FOCUS_FOLLOWS_MOUSE,
        "ui-command-toggle-focus-follows-mouse",
    ),
    (
        ids::TOGGLE_NEW_WINDOWS_TO_MAIN,
        "ui-label-new-windows-to-main",
    ),
    (ids::RELAUNCH_CONTROLLER, "ui-command-relaunch"),
    (
        ids::INCREASE_WINDOW_MAX_COUNT,
        "ui-command-increase-window-max-count",
    ),
    (
        ids::DECREASE_WINDOW_MAX_COUNT,
        "ui-command-decrease-window-max-count",
    ),
];

/// Spellings and indexed families the old table mapped by prefix or alias.
const FAMILY_PAIRS: [(&str, &str); 12] = [
    (ids::SCOPE_ALL_OUTPUTS, "ui-action-scope-all-outputs"),
    (ids::SCOPE_FOCUSED_OUTPUT, "ui-action-scope-output"),
    (ids::SCOPE_FOCUSED_SCREEN, "ui-action-scope-output"),
    (ids::ARRANGEMENT_SHARED, "ui-action-arrangement-shared"),
    (
        ids::ARRANGEMENT_INDEPENDENT_PER_OUTPUT,
        "ui-action-arrangement-independent",
    ),
    ("throw-space", "ui-command-throw-space"),
    ("focus-screen", "ui-command-focus-screen"),
    ("throw-screen", "ui-command-throw-screen"),
    ("throw-space-2", "ui-command-throw-space"),
    ("focus-screen-3", "ui-command-focus-screen"),
    ("throw-screen-1", "ui-command-throw-screen"),
    ("swap-screen-1", "ui-command-throw-screen"),
];

/// The only message name shared by several ids: the four custom commands.
fn custom_family() -> Vec<&'static str> {
    use strum::IntoEnumIterator;
    tessera_core::actions::CustomCommand::iter()
        .map(Into::into)
        .collect()
}

#[test]
fn command_message_ids_match_the_pre_move_table() {
    for (id, message) in GOLDEN.into_iter().chain(FAMILY_PAIRS).chain(
        custom_family()
            .into_iter()
            .map(|id| (id, "ui-command-custom")),
    ) {
        assert_eq!(
            command_message_id(id).map(|message| message.as_str()),
            Some(message),
            "message id for `{id}`"
        );
    }
}

#[test]
fn command_message_ids_are_injective_except_the_custom_family() {
    let mut by_message: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (id, _) in GOLDEN {
        let message = command_message_id(id).expect("golden ids are named");
        by_message.entry(message.as_str()).or_default().push(id);
    }

    for (message, ids) in &by_message {
        if *message == "ui-command-custom" {
            let mut found = ids.clone();
            found.sort_unstable();
            let mut expected = custom_family();
            expected.sort_unstable();
            assert_eq!(
                found, expected,
                "custom family must be exactly the custom commands"
            );
        } else {
            assert_eq!(ids.len(), 1, "`{message}` names more than one id: {ids:?}");
        }
    }
}
