// SPDX-License-Identifier: GPL-3.0-or-later
//! The stored entries follow a workspace whose number changes.

use std::collections::BTreeMap;

use super::bsp::stored_lists;
use super::decode::workspace_entry_from_raw;
use super::encode::promoted_field;
use super::output::EVERY_OUTPUT;
use super::{ENTRY_BSP_FLIPPED_FIELD, ENTRY_BSP_SPLITS_FIELD, ENTRY_OUTPUTS_FIELD};
use crate::{AppConfig, OUTPUT_LAYOUTS_KEY, RawValue, WORKSPACE_LAYOUTS_KEY};

impl AppConfig {
    /// Moves what is stored for each workspace of `moved` (old number to new number). What was
    /// stored under a number that another workspace takes belonged to a removed one and goes.
    /// The outputs `spanning` names show the same windows on every workspace: what is stored for
    /// them stays with the number `first`. Returns whether something changed.
    pub fn renumber_workspaces(
        &mut self,
        moved: &BTreeMap<u32, u32>,
        first: u32,
        spanning: &[&str],
    ) -> bool {
        let mut changed = false;
        if let Some(RawValue::Mapping(entries)) = self.extra.get_mut(WORKSPACE_LAYOUTS_KEY) {
            let before = entries.clone();
            *entries = renumber(entries, moved, first, |_| false);
            let first = first.to_string();
            if let Some(entry) = entries.get_mut(&first) {
                keep_spanning(entry, before.get(&first), spanning);
            }
            changed |= *entries != before;
        }
        if let Some(RawValue::Mapping(outputs)) = self.extra.get_mut(OUTPUT_LAYOUTS_KEY)
            && let Some(RawValue::Mapping(fields)) = outputs.get_mut(EVERY_OUTPUT)
        {
            for field in [ENTRY_BSP_SPLITS_FIELD, ENTRY_BSP_FLIPPED_FIELD] {
                if let Some(RawValue::Mapping(lists)) = fields.get_mut(field) {
                    let renamed = renumber(lists, moved, first, |rest| {
                        let output = rest.strip_prefix('/');
                        output.is_some_and(|output| is_of(output, spanning))
                    });
                    changed |= renamed != *lists;
                    *lists = renamed;
                }
            }
        }
        changed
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

/// Renames the keys `<number>` and `<number>/<output>`; any other key stays. A key that `spans`
/// belongs to an output on every workspace: the one with the number `first` keeps it.
fn renumber(
    entries: &BTreeMap<String, RawValue>,
    moved: &BTreeMap<u32, u32>,
    first: u32,
    spans: impl Fn(&str) -> bool,
) -> BTreeMap<String, RawValue> {
    entries
        .iter()
        .filter_map(|(key, value)| {
            let digits = key.find('/').unwrap_or(key.len());
            let (number, rest) = key.split_at(digits);
            let key = match number.parse() {
                Ok(number) if number == first && spans(rest) => key.clone(),
                Ok(number) => match moved.get(&number) {
                    Some(new) if *new == first && spans(rest) => return None,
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
