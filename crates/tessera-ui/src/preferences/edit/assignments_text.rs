// SPDX-License-Identifier: GPL-3.0-or-later
//! The text codec of the assignment and title tables: one line of text in the
//! edit box, parsed back into rows.

use super::super::{
    FieldError, WorkspaceAssignmentRow, escape_field, split_unescaped, unescape_field,
};
use tessera_core::rules::{DestinationMonitor, DestinationWorkspace, RuleDestination};
/// Titles as `a, b`; `\` escapes `\`, `;`, `|` and `,` inside a title.
pub fn titles_text(titles: &[String]) -> String {
    titles
        .iter()
        .map(|title| escape_field(title))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn parse_titles(text: &str) -> Vec<String> {
    split_unescaped(text, ',')
        .into_iter()
        .filter(|title| !title.is_empty())
        .map(unescape_field)
        .collect()
}

/// The rules as the edit box shows them: `id | title, title | workspace`, rows
/// separated by `;`, with `\` escaping `\`, `;`, `|` and `,` inside a field.
pub fn assignments_text(rows: &[WorkspaceAssignmentRow]) -> String {
    rows.iter()
        .map(|row| {
            let workspace = match row.destination.workspace {
                DestinationWorkspace::Current => "current".to_owned(),
                DestinationWorkspace::Named(workspace) => workspace.raw().to_string(),
            };
            format!(
                "{} | {} | {workspace}",
                escape_field(&row.id),
                titles_text(&row.window_titles),
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// Gives each edited row the switch of an old row, which the text cannot show.
///
/// Every old row serves at most one new row, and the passes run in order, so
/// inserting, deleting or reordering rows never flips a disabled rule: the
/// same app, titles and workspace; then the same app and titles; then the
/// same app at the same position (only the titles or workspace were edited).
/// A row nothing matches is a new rule and starts enabled.
pub(super) fn carry_enabled(old: &[WorkspaceAssignmentRow], rows: &mut [WorkspaceAssignmentRow]) {
    let mut unused: Vec<bool> = vec![true; old.len()];
    let mut carried: Vec<Option<(bool, DestinationMonitor)>> = vec![None; rows.len()];
    for pass in 0..3 {
        for (position, row) in rows.iter().enumerate() {
            if carried[position].is_some() {
                continue;
            }
            let found = old.iter().enumerate().find(|&(at, candidate)| {
                unused[at]
                    && candidate.id == row.id
                    && match pass {
                        0 => {
                            candidate.window_titles == row.window_titles
                                && candidate.destination.workspace == row.destination.workspace
                        }
                        1 => candidate.window_titles == row.window_titles,
                        _ => at == position,
                    }
            });
            if let Some((at, candidate)) = found {
                unused[at] = false;
                carried[position] =
                    Some((candidate.enabled, candidate.destination.monitor.clone()));
            }
        }
    }
    for (row, saved) in rows.iter_mut().zip(carried) {
        if let Some((enabled, monitor)) = saved {
            row.enabled = enabled;
            row.destination.monitor = monitor;
        }
    }
}

pub(super) fn parse_assignments(text: &str) -> Result<Vec<WorkspaceAssignmentRow>, FieldError> {
    split_unescaped(text, ';')
        .into_iter()
        .filter(|row| !row.is_empty())
        .map(|row| {
            let mut parts = split_unescaped(row, '|').into_iter();
            let (Some(id), Some(titles), Some(workspace), None) =
                (parts.next(), parts.next(), parts.next(), parts.next())
            else {
                return Err(FieldError::new(tessera_i18n::ids::ERROR_UI_RULE_EMPTY));
            };
            Ok(WorkspaceAssignmentRow {
                id: unescape_field(id),
                window_titles: parse_titles(titles),
                destination: RuleDestination {
                    workspace: match workspace {
                        "current" => DestinationWorkspace::Current,
                        workspace => DestinationWorkspace::Named(
                            tessera_core::model::WorkspaceId::new(workspace.parse().map_err(
                                |_| FieldError::new(tessera_i18n::ids::ERROR_UI_PREFERENCE_NUMBER),
                            )?),
                        ),
                    },
                    monitor: DestinationMonitor::Any,
                },
                // The text has no field for the switch; `carry_enabled` fills it
                // from the old rows (same id+titles+workspace, then same id and
                // titles, then same id by position), defaulting to enabled.
                enabled: true,
            })
        })
        .collect()
}
