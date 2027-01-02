// SPDX-License-Identifier: GPL-3.0-or-later
//! Workspace-assignment changes from the preferences window.

use super::*;

pub(super) fn set_workspace_assignments(
    session: &mut App,
    rows: Vec<tessera_ui::preferences::WorkspaceAssignmentRow>,
) -> Result<Option<Announcement>, AppError> {
    let rules = rows
        .into_iter()
        .filter(|row| !row.id.trim().is_empty())
        .map(|row| tessera_core::rules::WorkspaceRule {
            id: row.id,
            window_titles: row.window_titles,
            destination: row.destination,
            scope: None,
            enabled: row.enabled,
        })
        .collect::<Vec<_>>();
    session.store.config.set_window_workspaces(&rules);
    session.save_or_keep()?;
    Ok(None)
}

/// Drops the `index`-th assignment and keeps every other row as it is: the
/// remaining rows are matched to their saved entries, so their unknown fields
/// stay in the file.
pub(super) fn remove_workspace_assignment(
    session: &mut App,
    index: usize,
) -> Result<Option<Announcement>, AppError> {
    let mut rules = session.store.config.window_workspaces();
    if index >= rules.len() {
        return Err(unsupported("workspace-assignments"));
    }
    rules.remove(index);

    save_assignments(session, &rules)
}

/// Takes the `index`-th assignment to position `to`; the rows are matched to
/// their saved entries, so each keeps its unknown fields.
pub(super) fn move_workspace_assignment(
    session: &mut App,
    index: usize,
    to: usize,
) -> Result<Option<Announcement>, AppError> {
    let mut rules = session.store.config.window_workspaces();
    if index >= rules.len() || to >= rules.len() {
        return Err(unsupported("workspace-assignments"));
    }
    let rule = rules.remove(index);
    rules.insert(to, rule);

    save_assignments(session, &rules)
}

/// Puts a removed assignment back at its position, or last when the list has
/// become shorter.
pub(super) fn restore_workspace_assignment(
    session: &mut App,
    index: usize,
    row: tessera_ui::preferences::WorkspaceAssignmentRow,
) -> Result<Option<Announcement>, AppError> {
    if row.id.trim().is_empty() {
        return Err(unsupported("workspace-assignments"));
    }
    let mut rules = session.store.config.window_workspaces();
    rules.insert(
        index.min(rules.len()),
        tessera_core::rules::WorkspaceRule {
            id: row.id,
            window_titles: row.window_titles,
            destination: row.destination,
            scope: None,
            enabled: row.enabled,
        },
    );

    save_assignments(session, &rules)
}

/// Stores `rules` and saves, putting the configuration back as it was when the
/// write fails before the file is replaced.
pub(super) fn save_assignments(
    session: &mut App,
    rules: &[tessera_core::rules::WorkspaceRule],
) -> Result<Option<Announcement>, AppError> {
    let previous = session.store.config.clone();
    session.store.config.set_window_workspaces(rules);
    session.store.save_or_restore(previous)?;
    Ok(None)
}
