// SPDX-License-Identifier: GPL-3.0-or-later
//! Window-to-workspace assignment rules, stored in the
//! [`WINDOW_WORKSPACES_KEY`] extension. This module owns the row grammar: the
//! loader's validation and the typed reader decode a row the same way.

use std::collections::BTreeMap;

use tessera_core::model::WorkspaceId;
use tessera_core::rules::{
    DestinationMonitor, DestinationWorkspace, RuleDestination, StableMonitor, WorkspaceRule,
};

use crate::error::RowProblem;
use crate::{
    AppConfig, ENABLED_FIELD, ID_FIELD, RawValue, ValueError, WINDOW_TITLES_FIELD,
    WINDOW_WORKSPACES_KEY, WORKSPACE_FIELD,
};

const MONITOR_FIELD: &str = "monitor";
const MONITOR_KEY_FIELD: &str = "key";
const MONITOR_NAME_FIELD: &str = "name";

impl AppConfig {
    /// Valid workspace assignment rules stored in the extension map.
    pub fn window_workspaces(&self) -> Vec<WorkspaceRule> {
        let Some(RawValue::Sequence(entries)) = self.extra.get(WINDOW_WORKSPACES_KEY) else {
            return Vec::new();
        };
        entries.iter().filter_map(workspace_rule_from_raw).collect()
    }

    /// Reads the saved monitor assignments without decoding workspace-only rows.
    pub fn monitor_workspace_assignments(&self) -> impl Iterator<Item = WorkspaceRule> + '_ {
        let entries = match self.extra.get(WINDOW_WORKSPACES_KEY) {
            Some(RawValue::Sequence(entries)) => entries.as_slice(),
            _ => &[],
        };
        entries.iter().filter(|entry| matches!(entry, RawValue::Mapping(fields) if fields.contains_key(MONITOR_FIELD))).filter_map(workspace_rule_from_raw)
    }

    /// Stores assignment rows while retaining each row's extension fields.
    /// Unchanged rows are matched first, then edited rows by their position.
    /// Entries this version cannot interpret remain verbatim in the document.
    pub fn set_window_workspaces(&mut self, rules: &[WorkspaceRule]) -> bool {
        let old_entries = match self.extra.get(WINDOW_WORKSPACES_KEY) {
            Some(RawValue::Sequence(entries)) => entries.clone(),
            _ => Vec::new(),
        };
        let decoded = old_entries
            .iter()
            .map(workspace_rule_from_raw)
            .collect::<Vec<_>>();
        let valid_indices = decoded
            .iter()
            .enumerate()
            .filter_map(|(index, rule)| rule.as_ref().map(|_| index))
            .collect::<Vec<_>>();
        let mut used = vec![false; old_entries.len()];
        let mut sources = vec![None; rules.len()];
        // Match all unchanged occurrences before assigning edited ones. This
        // also keeps extensions attached when rows are reordered or removed.
        for (index, rule) in rules.iter().enumerate() {
            if let Some(source) = valid_indices
                .iter()
                .copied()
                .find(|&old| !used[old] && decoded[old].as_ref() == Some(rule))
            {
                sources[index] = Some(source);
                used[source] = true;
            }
        }
        for (index, rule) in rules.iter().enumerate() {
            if sources[index].is_some() {
                continue;
            }
            let same_position = (rules.len() == valid_indices.len())
                .then(|| valid_indices[index])
                .filter(|&old| !used[old]);
            let by_id_and_titles = |old: &usize| {
                !used[*old]
                    && decoded[*old].as_ref().is_some_and(|old_rule| {
                        old_rule.id == rule.id && old_rule.window_titles == rule.window_titles
                    })
            };
            // A row that lost or gained titles is still the same app's entry.
            let by_id = |old: &usize| {
                !used[*old]
                    && decoded[*old]
                        .as_ref()
                        .is_some_and(|old_rule| old_rule.id == rule.id)
            };
            let source = same_position.or_else(|| {
                valid_indices
                    .iter()
                    .copied()
                    .find(by_id_and_titles)
                    .or_else(|| valid_indices.iter().copied().find(by_id))
            });
            if let Some(source) = source {
                sources[index] = Some(source);
                used[source] = true;
            }
        }
        let mut values = Vec::with_capacity(rules.len());
        for (rule, source) in rules.iter().zip(sources) {
            let mut fields = source
                .and_then(|source| match &old_entries[source] {
                    RawValue::Mapping(fields) => Some(fields.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            fields.insert(ID_FIELD.into(), RawValue::String(rule.id.clone()));
            if !rule.window_titles.is_empty() || fields.contains_key(WINDOW_TITLES_FIELD) {
                fields.insert(
                    WINDOW_TITLES_FIELD.into(),
                    RawValue::Sequence(
                        rule.window_titles
                            .iter()
                            .cloned()
                            .map(RawValue::String)
                            .collect(),
                    ),
                );
            }
            match rule.destination.workspace {
                DestinationWorkspace::Current => {
                    fields.insert(WORKSPACE_FIELD.into(), RawValue::String("current".into()));
                }
                DestinationWorkspace::Named(workspace) => {
                    fields.insert(
                        WORKSPACE_FIELD.into(),
                        RawValue::Integer(i64::from(workspace.raw())),
                    );
                }
            }
            match &rule.destination.monitor {
                DestinationMonitor::Any => {
                    fields.remove(MONITOR_FIELD);
                }
                DestinationMonitor::Stable(monitor) => {
                    let mut monitor_fields = match fields.remove(MONITOR_FIELD) {
                        Some(RawValue::Mapping(fields)) => fields,
                        _ => BTreeMap::new(),
                    };
                    monitor_fields.insert(
                        MONITOR_KEY_FIELD.into(),
                        RawValue::String(monitor.key().to_owned()),
                    );
                    monitor_fields.insert(
                        MONITOR_NAME_FIELD.into(),
                        RawValue::String(monitor.name().to_owned()),
                    );
                    fields.insert(MONITOR_FIELD.into(), RawValue::Mapping(monitor_fields));
                }
            }
            // An enabled rule writes no field; an explicit `true` stays.
            if !rule.enabled {
                fields.insert(ENABLED_FIELD.into(), RawValue::Bool(false));
            } else if fields.get(ENABLED_FIELD) == Some(&RawValue::Bool(false)) {
                fields.remove(ENABLED_FIELD);
            }
            values.push(RawValue::Mapping(fields));
        }
        values.extend(
            old_entries
                .into_iter()
                .zip(decoded)
                .filter_map(|(entry, decoded)| decoded.is_none().then_some(entry)),
        );
        let next = RawValue::Sequence(values);
        if self.extra.get(WINDOW_WORKSPACES_KEY) == Some(&next) {
            return false;
        }
        self.extra.insert(WINDOW_WORKSPACES_KEY.into(), next);
        true
    }
}

/// Decodes one assignment row, or names what is wrong with it (the text
/// follows `workspace assignment <index>` in the load diagnostic).
fn decode_rule(entry: &RawValue) -> Result<WorkspaceRule, RowProblem> {
    let RawValue::Mapping(fields) = entry else {
        return Err(RowProblem::NotAnObject);
    };
    let id = match fields.get(ID_FIELD) {
        Some(RawValue::String(id)) if !id.trim().is_empty() => id,
        _ => return Err(RowProblem::BadId),
    };
    let monitor = match fields.get(MONITOR_FIELD) {
        None => DestinationMonitor::Any,
        Some(RawValue::Mapping(monitor_fields)) => {
            let key = match monitor_fields.get(MONITOR_KEY_FIELD) {
                Some(RawValue::String(key)) if !key.trim().is_empty() => key,
                _ => return Err(RowProblem::BadMonitor),
            };
            let name = match monitor_fields.get(MONITOR_NAME_FIELD) {
                Some(RawValue::String(name)) if !name.trim().is_empty() => name,
                _ => return Err(RowProblem::BadMonitor),
            };
            let monitor =
                StableMonitor::new(key.clone(), name.clone()).ok_or(RowProblem::BadMonitor)?;
            DestinationMonitor::Stable(monitor)
        }
        Some(_) => return Err(RowProblem::BadMonitor),
    };
    let workspace = match fields.get(WORKSPACE_FIELD) {
        Some(RawValue::Integer(value)) => u32::try_from(*value)
            .ok()
            .map(WorkspaceId::new)
            .map(DestinationWorkspace::Named),
        Some(RawValue::Unsigned(value)) => u32::try_from(*value)
            .ok()
            .map(WorkspaceId::new)
            .map(DestinationWorkspace::Named),
        Some(RawValue::String(value)) if value == "current" => Some(DestinationWorkspace::Current),
        None if matches!(&monitor, DestinationMonitor::Stable(_)) => {
            Some(DestinationWorkspace::Current)
        }
        _ => None,
    }
    .ok_or(RowProblem::BadWorkspace)?;
    let destination = RuleDestination { workspace, monitor };
    let window_titles = match fields.get(WINDOW_TITLES_FIELD) {
        None => Vec::new(),
        Some(RawValue::Sequence(items)) => items
            .iter()
            .map(|item| match item {
                RawValue::String(title) => Some(title.clone()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .ok_or(RowProblem::BadTitles)?,
        Some(_) => return Err(RowProblem::BadTitles),
    };
    let enabled = match fields.get(ENABLED_FIELD) {
        None => true,
        Some(RawValue::Bool(value)) => *value,
        Some(_) => return Err(RowProblem::BadEnabled),
    };
    Ok(WorkspaceRule {
        id: id.clone(),
        window_titles,
        destination,
        scope: None,
        enabled,
    })
}

fn workspace_rule_from_raw(entry: &RawValue) -> Option<WorkspaceRule> {
    decode_rule(entry).ok()
}

/// Names the first assignment row that cannot be read, for the load
/// diagnostic, or `Ok` when every row is valid.
pub(crate) fn validate(items: &[RawValue]) -> Result<(), ValueError> {
    for (index, item) in items.iter().enumerate() {
        decode_rule(item).map_err(|problem| ValueError::WorkspaceAssignment { index, problem })?;
    }
    Ok(())
}

/// Paths of the fields on valid rows this version does not read. Rows that
/// cannot be read already have their own diagnostic, and every field is kept
/// on save either way.
pub(crate) fn unsupported_fields(items: &[RawValue]) -> Vec<String> {
    let mut paths = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let RawValue::Mapping(fields) = item else {
            continue;
        };
        if decode_rule(item).is_err() {
            continue;
        }
        paths.extend(
            fields
                .keys()
                .filter(|key| {
                    !matches!(
                        key.as_str(),
                        ID_FIELD
                            | WORKSPACE_FIELD
                            | WINDOW_TITLES_FIELD
                            | ENABLED_FIELD
                            | MONITOR_FIELD
                    )
                })
                .map(|key| format!("{WINDOW_WORKSPACES_KEY}[{index}].{key}")),
        );
        if let Some(RawValue::Mapping(monitor_fields)) = fields.get(MONITOR_FIELD) {
            paths.extend(
                monitor_fields
                    .keys()
                    .filter(|key| !matches!(key.as_str(), MONITOR_KEY_FIELD | MONITOR_NAME_FIELD))
                    .map(|key| format!("{WINDOW_WORKSPACES_KEY}[{index}].{MONITOR_FIELD}.{key}")),
            );
        }
    }
    paths
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn row(fields: &[(&str, RawValue)]) -> RawValue {
        RawValue::Mapping(
            fields
                .iter()
                .map(|(key, value)| ((*key).to_owned(), value.clone()))
                .collect::<BTreeMap<_, _>>(),
        )
    }

    /// The loader's messages, unchanged since the validator had its own copy
    /// of the grammar, and the reader skips exactly the rows they name.
    #[test]
    fn the_loader_and_the_reader_read_a_row_the_same_way() {
        let id = ("id", RawValue::String("firefox".into()));
        let workspace = ("workspace", RawValue::Unsigned(2));
        let cases = [
            (RawValue::String("firefox".into()), "must be an object"),
            (
                row(std::slice::from_ref(&workspace)),
                "requires a non-empty string id",
            ),
            (
                row(&[("id", RawValue::String(" ".into())), workspace.clone()]),
                "requires a non-empty string id",
            ),
            (
                row(std::slice::from_ref(&id)),
                "workspace must be a non-negative index or 'current'; a monitor can omit it",
            ),
            (
                row(&[id.clone(), ("workspace", RawValue::Integer(-1))]),
                "workspace must be a non-negative index or 'current'; a monitor can omit it",
            ),
            (
                row(&[
                    id.clone(),
                    ("workspace", RawValue::Unsigned(u64::from(u32::MAX) + 1)),
                ]),
                "workspace must be a non-negative index or 'current'; a monitor can omit it",
            ),
            (
                row(&[
                    id.clone(),
                    workspace.clone(),
                    ("window-titles", RawValue::Null),
                ]),
                "window-titles must be a list of strings",
            ),
            (
                row(&[
                    id.clone(),
                    workspace.clone(),
                    (
                        "window-titles",
                        RawValue::Sequence(vec![RawValue::Integer(1)]),
                    ),
                ]),
                "window-titles must be a list of strings",
            ),
        ];
        for (entry, problem) in cases {
            let valid = row(&[id.clone(), workspace.clone()]);
            assert_eq!(
                validate(&[valid, entry.clone()]).unwrap_err().to_string(),
                format!("workspace assignment 1 {problem}")
            );
            assert_eq!(workspace_rule_from_raw(&entry), None);
        }
        let entry = row(&[
            id.clone(),
            ("workspace", RawValue::Integer(i64::from(u32::MAX))),
            (
                "window-titles",
                RawValue::Sequence(vec![RawValue::String("Mail".into())]),
            ),
        ]);
        assert_eq!(validate(std::slice::from_ref(&entry)), Ok(()));
        assert_eq!(
            workspace_rule_from_raw(&entry),
            Some(WorkspaceRule {
                enabled: true,
                id: "firefox".into(),
                window_titles: vec!["Mail".into()],
                destination: RuleDestination::named(WorkspaceId::new(u32::MAX)),
                scope: None,
            })
        );
    }
}
