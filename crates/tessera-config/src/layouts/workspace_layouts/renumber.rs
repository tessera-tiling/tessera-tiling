// SPDX-License-Identifier: GPL-3.0-or-later
//! The stored entries follow a workspace whose number changes.

use std::collections::BTreeMap;

use super::bsp::stored_lists;
use super::decode::workspace_entry_from_raw;
use super::encode::promoted_field;
use super::{ENTRY_BSP_FLIPPED_FIELD, ENTRY_BSP_SPLITS_FIELD, ENTRY_OUTPUTS_FIELD};
use crate::{AppConfig, RawValue, SPANNING_OUTPUTS_KEY};

impl AppConfig {
    /// Moves what is stored for each workspace of `moved` (old number to new number). What was
    /// stored under a number that another workspace takes belonged to a removed one and goes.
    /// The outputs last seen with the same windows on every workspace keep what is stored for them
    /// with the number `first`. Returns whether something changed.
    pub fn renumber_workspaces(&mut self, moved: &BTreeMap<u32, u32>, first: u32) -> bool {
        let spanning = self.spanning_outputs();
        let spanning = &spanning.iter().map(String::as_str).collect::<Vec<_>>();
        let mut changed = false;
        let shown = self.active_layout().or(self.layouts.first().copied());
        for entries in self.workspace_maps_mut() {
            let before = entries.clone();
            *entries = renumber(&before, moved, first, spanning);
            let first = first.to_string();
            if let Some(entry) = entries.get_mut(&first) {
                keep_spanning(entry, before.get(&first), spanning);
            } else if let Some(layout) = shown {
                // Nothing is stored for the workspace that is the first one now: it gets the layout
                // it shows, and only as the place of what an output keeps.
                let mut entry = RawValue::String(layout.key().to_owned());
                keep_spanning(&mut entry, before.get(&first), spanning);
                if matches!(entry, RawValue::Mapping(_)) {
                    entries.insert(first, entry);
                }
            }
            changed |= *entries != before;
        }
        changed
    }

    /// The storage keys of the outputs that showed the same windows on every workspace when they
    /// were last seen.
    fn spanning_outputs(&self) -> Vec<String> {
        let Some(RawValue::Sequence(listed)) = self.extra.get(SPANNING_OUTPUTS_KEY) else {
            return Vec::new();
        };
        let keys = listed.iter().filter_map(|output| match output {
            RawValue::String(output) => Some(output.clone()),
            _ => None,
        });
        keys.collect()
    }

    /// Stores for each output of `seen` whether it shows the same windows on every workspace. An
    /// output that is not in `seen` keeps what is stored. Returns whether something changed.
    pub fn remember_spanning_outputs(&mut self, seen: &BTreeMap<&str, bool>) -> bool {
        let before = match self.extra.get(SPANNING_OUTPUTS_KEY) {
            None => Vec::new(),
            Some(RawValue::Sequence(listed)) => listed.clone(),
            // A value the user wrote by hand stays as it is.
            Some(_) => return false,
        };
        let mut listed = before.clone();
        listed.retain(|output| {
            !matches!(output, RawValue::String(output) if seen.get(output.as_str()) == Some(&false))
        });
        for (output, _) in seen.iter().filter(|(_, spans)| **spans) {
            let output = RawValue::String((*output).to_owned());
            if !listed.contains(&output) {
                listed.push(output);
            }
        }
        if listed == before {
            return false;
        }
        self.extra
            .insert(SPANNING_OUTPUTS_KEY.to_owned(), RawValue::Sequence(listed));
        true
    }
}

/// Whether `key` (`output` or `output:layout`) belongs to one of `outputs`.
fn is_of(key: &str, outputs: &[&str]) -> bool {
    outputs.iter().any(|output| {
        key.strip_prefix(output)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
    })
}

/// Gives `entry`, which now has the first number, what `before` held for the outputs `spanning`.
/// An entry or a field that cannot be read stays as it is.
fn keep_spanning(entry: &mut RawValue, before: Option<&RawValue>, spanning: &[&str]) {
    let Some(own) = workspace_entry_from_raw(entry) else {
        return;
    };
    for field in [
        ENTRY_OUTPUTS_FIELD,
        ENTRY_BSP_SPLITS_FIELD,
        ENTRY_BSP_FLIPPED_FIELD,
    ] {
        if let RawValue::Mapping(fields) = &mut *entry
            && let Some(RawValue::Mapping(values)) = fields.get_mut(field)
        {
            values.retain(|key, _| !is_of(key, spanning));
        }
        let kept: Vec<_> = match before {
            Some(RawValue::Mapping(fields)) => stored_lists(Some(fields), field, |key, value| {
                is_of(key, spanning).then(|| value.clone())
            })
            .collect(),
            _ => Vec::new(),
        };
        if !kept.is_empty()
            && let Ok(values) = promoted_field(entry, own.layout, field)
        {
            values.extend(kept);
        }
    }
}

/// Renames the keys `<number>` and `<number>/<output>`; any other key stays. An output `spanning`
/// names keeps the key with the number `first`.
fn renumber(
    entries: &BTreeMap<String, RawValue>,
    moved: &BTreeMap<u32, u32>,
    first: u32,
    spanning: &[&str],
) -> BTreeMap<String, RawValue> {
    entries
        .iter()
        .filter_map(|(key, value)| {
            let digits = key.find('/').unwrap_or(key.len());
            let (number, rest) = key.split_at(digits);
            let output = rest.strip_prefix('/');
            let spans = output.is_some_and(|output| is_of(output, spanning));
            let key = match number.parse() {
                Ok(number) if spans && number == first => key.clone(),
                Ok(number) => match moved.get(&number) {
                    Some(new) if spans && *new == first => return None,
                    Some(new) => format!("{new}{rest}"),
                    None if moved.values().any(|taken| *taken == number) => return None,
                    None => key.clone(),
                },
                Err(_) => key.clone(),
            };
            Some((key, value.clone()))
        })
        .collect()
}
