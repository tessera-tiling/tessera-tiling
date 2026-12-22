// SPDX-License-Identifier: GPL-3.0-or-later
//! The stored entries follow a workspace whose number changes.

use std::collections::BTreeMap;

use crate::{AppConfig, RawValue};

impl AppConfig {
    /// Moves what is stored for each workspace of `moved` (old number to new number). What was
    /// stored under a number that another workspace takes belonged to a removed one and goes.
    /// Returns whether something changed.
    pub fn renumber_workspaces(&mut self, moved: &BTreeMap<u32, u32>) -> bool {
        let mut changed = false;
        for entries in self.workspace_maps_mut() {
            changed |= renumber(entries, moved);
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
