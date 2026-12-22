// SPDX-License-Identifier: GPL-3.0-or-later
//! The stored entries follow a workspace whose number changes.

use std::collections::BTreeMap;

use super::output::EVERY_OUTPUT;
use super::{ENTRY_BSP_FLIPPED_FIELD, ENTRY_BSP_SPLITS_FIELD};
use crate::{AppConfig, OUTPUT_LAYOUTS_KEY, RawValue, WORKSPACE_LAYOUTS_KEY};

impl AppConfig {
    /// Moves what is stored for each workspace of `moved` (old number to new number). What was
    /// stored under a number that another workspace takes belonged to a removed one and goes.
    /// Returns whether something changed.
    pub fn renumber_workspaces(&mut self, moved: &BTreeMap<u32, u32>) -> bool {
        let mut changed = false;
        if let Some(RawValue::Mapping(entries)) = self.extra.get_mut(WORKSPACE_LAYOUTS_KEY) {
            changed |= renumber(entries, moved);
        }
        if let Some(RawValue::Mapping(outputs)) = self.extra.get_mut(OUTPUT_LAYOUTS_KEY)
            && let Some(RawValue::Mapping(fields)) = outputs.get_mut(EVERY_OUTPUT)
        {
            for field in [ENTRY_BSP_SPLITS_FIELD, ENTRY_BSP_FLIPPED_FIELD] {
                if let Some(RawValue::Mapping(lists)) = fields.get_mut(field) {
                    changed |= renumber(lists, moved);
                }
            }
        }
        changed
    }
}

/// Renames the keys `<number>` and `<number>/<output>`; any other key stays.
fn renumber(entries: &mut BTreeMap<String, RawValue>, moved: &BTreeMap<u32, u32>) -> bool {
    let renamed: BTreeMap<_, _> = entries
        .iter()
        .filter_map(|(key, value)| {
            let digits = key.find('/').unwrap_or(key.len());
            let (number, rest) = key.split_at(digits);
            let key = match number.parse() {
                Ok(number) => match moved.get(&number) {
                    Some(new) => format!("{new}{rest}"),
                    None if moved.values().any(|taken| *taken == number) => return None,
                    None => key.clone(),
                },
                Err(_) => key.clone(),
            };
            Some((key, value.clone()))
        })
        .collect();
    let changed = renamed != *entries;
    *entries = renamed;
    changed
}
