// SPDX-License-Identifier: GPL-3.0-or-later
//! Shortcut changes from the preferences window. Each has its own rollback (file and
//! registration), so none goes through the session snapshot `apply_change` takes.

use super::*;

pub(super) fn apply(
    session: &mut App,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    match change {
        PreferencesChange::SetShortcut {
            shortcut,
            accelerator,
        } => apply_shortcut_change(session, shortcut, &accelerator).map(|()| None),
        PreferencesChange::SetCommandShortcut {
            command,
            accelerator,
        } => {
            if !tessera_core::actions::action_ids()
                .iter()
                .any(|id| id == &command)
            {
                return Err(unsupported("shortcut"));
            }
            apply_command_shortcut_change(session, &command, &accelerator).map(|()| None)
        }
        PreferencesChange::SetModifierGroup { group, modifiers } => {
            apply_modifier_group_change(session, group, modifiers).map(|()| None)
        }
        _ => Err(misrouted()),
    }
}
