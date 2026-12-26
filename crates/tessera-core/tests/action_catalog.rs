// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests moved out of `src/actions.rs`: they use only the public API of `tessera_core::actions`.

use std::collections::HashSet;

use tessera_core::actions::*;
use tessera_core::commands::{ScreenTarget, WorkspaceTarget};
use tessera_core::layout::LayoutId;
use tessera_core::{ArrangementMode, Command, OutputId, TilingScope};

#[test]
fn ids_are_unique() {
    let mut seen = HashSet::new();
    for definition in action_definitions() {
        assert!(
            seen.insert(definition.id),
            "duplicate id `{}`",
            definition.id
        );
    }
}

#[test]
fn default_chords_are_unique() {
    let mut seen = HashSet::new();
    for chord in action_definitions().iter().filter_map(|d| d.default_chord) {
        assert!(seen.insert(chord), "duplicate default chord `{chord}`");
    }
}

#[test]
fn every_action_definition_has_one_shortcut_and_one_id() {
    for definition in action_definitions() {
        assert_eq!(definition.action.as_str(), definition.id);
        assert_eq!(
            ShortcutAction::from_key(definition.id),
            Some(definition.action)
        );
    }
}

#[test]
fn lookup_matches_table() {
    let definition = action_definition("toggle-float").expect("known action");
    assert_eq!(definition.command, Command::ToggleFloat);
    assert!(action_definition("tile-window").is_none());
}

/// The layout selection ids are derived from the layout vocabulary, so the
/// spelling of an id and the layout it names cannot drift apart.
#[test]
fn layout_selection_ids_are_derived_from_the_layout_table() {
    for definition in layout_selection_definitions() {
        assert_eq!(
            layout_selection_layout(definition.id),
            Some(definition.layout),
            "`{}` must name its layout",
            definition.id
        );
        assert_eq!(
            layout_selection_definition_for_id(definition.id).map(|d| d.layout),
            Some(definition.layout)
        );
    }
    assert_eq!(layout_selection_layout("select-not-a-layout"), None);
    assert_eq!(layout_selection_layout("cycle-layout"), None);
}

/// The default chord table is the one source every crate reads, so it must
/// hold every chord exactly once and never repeat an action id.
#[test]
fn the_default_chord_table_holds_every_chord_once() {
    let chords = default_chords();
    let mut seen_ids = HashSet::new();
    let mut seen_chords = HashSet::new();
    for entry in &chords {
        assert!(seen_ids.insert(entry.id), "duplicate id `{}`", entry.id);
        assert!(
            seen_chords.insert(entry.chord),
            "duplicate default chord `{}`",
            entry.chord
        );
    }
    // Every chord of the parameterless table is present.
    for definition in action_definitions() {
        let Some(chord) = definition.default_chord else {
            continue;
        };
        assert!(
            chords
                .iter()
                .any(|entry| entry.id == definition.id && entry.chord == chord),
            "`{}` must keep its default chord `{chord}`",
            definition.id
        );
    }
    // And every chord of the layout selection family is present too.
    for definition in layout_selection_definitions() {
        assert!(
            chords
                .iter()
                .any(|entry| entry.id == definition.id && entry.chord == definition.default_chord),
            "`{}` must keep its default chord `{}`",
            definition.id,
            definition.default_chord
        );
    }
    // An action without a default chord is absent from the table.
    for definition in action_definitions() {
        if definition.default_chord.is_none() {
            assert!(
                !chords.iter().any(|entry| entry.id == definition.id),
                "`{}` has no default chord",
                definition.id
            );
        }
    }
}

const OUTPUT_A: OutputId = OutputId::new(0);
const OUTPUT_B: OutputId = OutputId::new(1);

/// The core action table resolves the numbered screen and space families, so
/// every surface that names an action gets the same command from `tessera-core`.
#[test]
fn numbered_screen_and_space_actions_resolve_to_zero_based_commands() {
    assert_eq!(
        action_command("focus-screen-2"),
        Some(Command::FocusScreen(ScreenTarget::Index(1)))
    );
    assert_eq!(
        action_command("throw-screen-3"),
        Some(Command::ThrowScreen(ScreenTarget::Index(2)))
    );
    assert_eq!(
        action_command("swap-screen-1"),
        Some(Command::ThrowScreen(ScreenTarget::Index(0)))
    );
    assert_eq!(
        action_command("throw-space-16"),
        Some(Command::ThrowWorkspace(WorkspaceTarget::Index(15)))
    );
    assert_eq!(action_command("throw-space-0"), None);
    assert_eq!(action_command("focus-screen-0"), None);
    assert_eq!(action_command("focus-screen-x"), None);
}

#[test]
fn relaunch_alias_resolves_to_the_canonical_controller_action() {
    assert_eq!(action_command("relaunch"), Some(Command::Relaunch));
    assert_eq!(
        action_command("relaunch-controller"),
        Some(Command::Relaunch)
    );
}

#[test]
fn indexed_families_parse_one_based_indices() {
    assert_eq!(
        parse_indexed("focus-screen-5"),
        Some((IndexedFamily::FocusScreen, 5))
    );
    assert_eq!(
        parse_indexed("throw-screen-1"),
        Some((IndexedFamily::ThrowScreen, 1))
    );
    assert_eq!(
        parse_indexed("swap-screen-2"),
        Some((IndexedFamily::SwapScreen, 2))
    );
    assert_eq!(
        parse_indexed("throw-space-16"),
        Some((IndexedFamily::ThrowSpace, 16))
    );
    assert_eq!(parse_indexed("throw-space-0"), None);
    assert_eq!(parse_indexed("focus-cw"), None);
}

#[test]
fn every_listed_core_action_resolves_to_a_command() {
    let ids = action_ids();
    let unique: HashSet<&String> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len(), "duplicate action ids");
    for id in &ids {
        assert!(action_command(id).is_some(), "no command for `{id}`");
    }
    assert!(ids.contains(&format!("focus-screen-{MAX_SCREEN_ACTION}")));
    assert!(ids.contains(&format!("throw-space-{MAX_SPACE_ACTION}")));
    assert!(!ids.contains(&format!("focus-screen-{}", MAX_SCREEN_ACTION + 1)));
}

#[test]
fn runtime_actions_need_the_focused_output_only_for_scope_focused() {
    assert_eq!(
        action_command("scope-all-outputs"),
        Some(Command::SelectScope(TilingScope::AllOutputs))
    );
    assert_eq!(action_command("scope-focused-output"), None);
    assert_eq!(
        action_command_for("scope-focused-screen", None),
        None,
        "without a focused output the scope cannot be named"
    );
    assert_eq!(
        action_command_for("scope-focused-output", Some(OUTPUT_B)),
        Some(Command::SelectScope(TilingScope::Output(OUTPUT_B)))
    );
}

/// The four "use <layout>" commands are chord-bindable actions of the core:
/// listed right after the layout cycle, each resolving to its layout.
#[test]
fn layout_selection_commands_are_listed_and_resolve_in_the_core() {
    let listed = action_ids();
    let backward = listed
        .iter()
        .position(|id| id == ids::CYCLE_LAYOUT_BACKWARD)
        .expect("the backward cycle is listed");
    assert_eq!(
        listed[backward + 1..backward + 5],
        [
            ids::SELECT_TALL_LAYOUT,
            ids::SELECT_WIDE_LAYOUT,
            ids::SELECT_MAXIMIZED_LAYOUT,
            ids::SELECT_COLUMN_LAYOUT,
        ]
    );
    for definition in layout_selection_definitions() {
        assert_eq!(
            action_command(definition.id),
            Some(Command::ToggleLayout(definition.layout)),
            "`{}` must select its layout",
            definition.id
        );
    }
    // A user-bound layout outside the four still resolves.
    assert_eq!(
        action_command("select-grid-layout"),
        Some(Command::ToggleLayout(LayoutId::Grid))
    );
    assert_eq!(action_command("select-not-a-layout"), None);
}

/// The canonical id constants are the single source of truth for the action
/// vocabulary. Every constant must name a row of the table, and the table must
/// not spell an id that the constants do not cover.
#[test]
fn canonical_id_constants_cover_the_action_table() {
    let constants = ids::ALL;
    let table = action_ids();
    let table: std::collections::HashSet<&str> = table.iter().map(String::as_str).collect();

    for id in constants {
        assert!(
            table.contains(id),
            "canonical id `{id}` must be a row of the action table"
        );
        assert!(
            parse_indexed(id).is_none(),
            "canonical id `{id}` must not belong to a numbered family"
        );
    }

    use strum::IntoEnumIterator;
    let covered: std::collections::HashSet<&str> = constants
        .iter()
        .copied()
        .chain(CustomCommand::iter().map(Into::into))
        .chain(layout_selection_definitions().iter().map(|d| d.id))
        .collect();
    for id in &table {
        // The numbered families are built from a prefix and an index, so they
        // are covered by `parse_indexed` rather than by a constant.
        if parse_indexed(id).is_some() {
            continue;
        }
        assert!(
            covered.contains(id),
            "action table id `{id}` has no canonical constant"
        );
    }
}

/// The runtime ids are action names too, so they get canonical constants as
/// well and the list itself is built from them.
#[test]
fn runtime_action_ids_are_backed_by_canonical_constants() {
    let expected = [
        ids::SCOPE_ALL_OUTPUTS,
        ids::SCOPE_FOCUSED_OUTPUT,
        ids::SCOPE_FOCUSED_SCREEN,
        ids::ARRANGEMENT_SHARED,
        ids::ARRANGEMENT_INDEPENDENT_PER_OUTPUT,
    ];
    assert_eq!(RUNTIME_ACTION_IDS, expected.as_slice());
}

/// Every runtime action id resolves to its pinned core command under an
/// explicit focused output.
#[test]
fn every_runtime_action_id_resolves_to_its_command() {
    let table: [(&str, Option<Command>); 5] = [
        (
            ids::SCOPE_ALL_OUTPUTS,
            Some(Command::SelectScope(TilingScope::AllOutputs)),
        ),
        (
            ids::SCOPE_FOCUSED_OUTPUT,
            Some(Command::SelectScope(TilingScope::Output(OUTPUT_A))),
        ),
        (
            ids::SCOPE_FOCUSED_SCREEN,
            Some(Command::SelectScope(TilingScope::Output(OUTPUT_A))),
        ),
        (
            ids::ARRANGEMENT_SHARED,
            Some(Command::SelectArrangement(ArrangementMode::Shared)),
        ),
        (
            ids::ARRANGEMENT_INDEPENDENT_PER_OUTPUT,
            Some(Command::SelectArrangement(
                ArrangementMode::IndependentPerOutput,
            )),
        ),
    ];

    for (id, expected) in table {
        assert_eq!(
            action_command_for(id, Some(OUTPUT_A)),
            expected,
            "action `{id}` must resolve to `{expected:?}`"
        );
    }
}

use strum::IntoEnumIterator;

/// Every table action and every custom command round-trips name <-> variant,
/// and the `ids` constants agree with the `CustomCommand` spelling.
#[test]
fn every_action_round_trips_through_its_table() {
    for definition in action_definitions().iter().map(|d| (d.id, d.action)).chain(
        layout_selection_definitions()
            .iter()
            .map(|d| (d.id, d.action)),
    ) {
        let (id, action) = definition;
        assert_eq!(ShortcutAction::from_key(id), Some(action), "{id}");
        assert_eq!(action.as_str(), id);
    }
    for command in CustomCommand::iter() {
        assert_eq!(command.as_ref().parse::<CustomCommand>(), Ok(command));
        assert_eq!(
            action_command(command.as_ref()),
            Some(Command::CustomLayoutCommand(command))
        );
    }
    assert_eq!(CustomCommand::iter().count(), 4);
    assert_eq!(ShortcutAction::from_key("command5"), None);
    for name in ["", "command0", "command5", "Command1", "command1 "] {
        assert_eq!(
            name.parse::<CustomCommand>(),
            Err(ParseCustomCommandError(name.to_owned())),
            "{name:?}"
        );
    }
    assert_eq!(action_command("command5"), None);
}

#[test]
fn select_layout_ids_are_built_from_the_layout_key_without_a_table_entry() {
    assert_eq!(
        ShortcutAction::SelectLayout(LayoutId::Grid).as_str(),
        "select-grid-layout"
    );
    assert_eq!(
        ShortcutAction::SelectLayout(LayoutId::Tall).as_str(),
        ids::SELECT_TALL_LAYOUT
    );
    assert_eq!(
        layout_selection_layout(&ShortcutAction::SelectLayout(LayoutId::Grid).as_str()),
        Some(LayoutId::Grid)
    );
}

#[test]
fn working_set_slots_are_private_to_registration() {
    assert_eq!(ShortcutAction::from_key("open-session-3"), None);
    assert!(
        !action_definitions()
            .iter()
            .any(|d| d.id == "open-session-3")
    );
}
