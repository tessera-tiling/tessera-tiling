// SPDX-License-Identifier: GPL-3.0-or-later
//! Numbered action ids cover screens 1-5 and spaces 1-16.

use tessera_core::Command;
use tessera_core::actions::{
    self, ConfigurableAction, CustomCommand, ShortcutAction, action_command, action_definition, ids,
};
use tessera_core::commands::{Direction, ScreenTarget, WorkspaceTarget};

#[test]
fn space_actions_cover_one_to_sixteen() {
    let ids = actions::action_ids();
    for index in 1..=16 {
        let id = format!("throw-space-{index}");
        assert!(ids.contains(&id), "missing action id `{id}`");
        assert_eq!(
            action_command(&id),
            Some(Command::ThrowWorkspace(WorkspaceTarget::Index(index - 1)))
        );
    }
    assert!(!ids.contains(&"throw-space-17".to_owned()));
}

#[test]
fn fifth_screen_maps_to_zero_based_index() {
    assert_eq!(
        action_command("focus-screen-5"),
        Some(Command::FocusScreen(ScreenTarget::Index(4)))
    );
}

#[test]
fn ui_shortcut_rows_resolve_through_the_table() {
    for action in ConfigurableAction::ALL {
        let definition = action_definition(action.action_id())
            .unwrap_or_else(|| panic!("`{}` must be in the table", action.action_id()));
        assert_eq!(
            action_command(action.action_id()),
            Some(definition.command.clone())
        );
    }
}

/// `swap-screen-N` is bindable from the configuration and resolves to the same
/// command and grab action.
#[test]
fn numbered_swap_screen_binding_reaches_the_grab_action() {
    for index in 1..=5 {
        let id = format!("swap-screen-{index}");
        assert_eq!(
            action_command(&id),
            Some(Command::ThrowScreen(ScreenTarget::Index(index - 1))),
            "`{id}` must resolve to the numbered throw-screen command"
        );
        assert_eq!(
            ShortcutAction::from_key(&id),
            Some(ShortcutAction::SwapOutput(index as u8)),
            "`{id}` must reach the backend grab action"
        );
    }
}

#[test]
fn indices_and_defaults_share_one_translation_boundary() {
    assert_eq!(
        action_command("throw-space-1"),
        Some(Command::ThrowWorkspace(WorkspaceTarget::Index(0)))
    );
    assert_eq!(
        action_command("focus-screen-2"),
        Some(Command::FocusScreen(ScreenTarget::Index(1)))
    );
    assert_eq!(action_command("throw-space-0"), None);
    assert_eq!(
        action_command("command4"),
        Some(Command::CustomLayoutCommand(CustomCommand::Command4))
    );
    assert_eq!(action_command("relaunch"), Some(Command::Relaunch));
    assert_eq!(
        action_command("focus-cw"),
        Some(Command::Focus(Direction::Clockwise))
    );
}

/// The backend spells its shortcut ids with the canonical vocabulary of
/// `tessera-core`. A backend id that the core does not own would be a command
/// the core cannot resolve, so the two tables must not drift apart.
#[test]
fn backend_shortcut_ids_are_canonical_core_ids() {
    let backend_ids = [
        "cycle-layout",
        "cycle-layout-backward",
        "shrink-main",
        "expand-main",
        "increase-main",
        "decrease-main",
        "focus-ccw",
        "focus-cw",
        "focus-main",
        "focus-screen-ccw",
        "focus-screen-cw",
        "swap-ccw",
        "swap-cw",
        "swap-main",
        "swap-screen-ccw",
        "swap-screen-cw",
        "throw-space-left",
        "throw-space-right",
        "toggle-float",
        "toggle-sticky",
        "display-current-layout",
        "toggle-tiling",
        "enable-tiling",
        "disable-tiling",
        "reevaluate-windows",
        "restore-window-positions",
        "toggle-focus-follows-mouse",
        "toggle-new-windows-to-main",
        "relaunch-controller",
        "increase-window-max-count",
        "decrease-window-max-count",
        "command1",
        "command2",
        "command3",
        "command4",
        "select-tall-layout",
        "select-wide-layout",
        "select-maximized-layout",
        "select-column-layout",
    ];

    for id in backend_ids {
        let action = ShortcutAction::from_key(id)
            .unwrap_or_else(|| panic!("`{id}` must be a backend shortcut action"));
        assert_eq!(action.as_str(), id, "`{id}` must round trip");
        assert!(
            action_command(id).is_some(),
            "`{id}` must resolve to a core command"
        );
    }

    // The layout family names a layout, so it is not a row of the
    // parameterless table even though the core resolves it.
    assert!(!ids::ALL.contains(&"select-tall-layout"));
}
