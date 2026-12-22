// SPDX-License-Identifier: GPL-3.0-or-later
//! The workspace number of each desktop, for a system that names its desktops and numbers none.

use std::collections::{BTreeMap, BTreeSet};

use super::output::EVERY_OUTPUT;
use super::{ENTRY_BSP_FLIPPED_FIELD, ENTRY_BSP_SPLITS_FIELD};
use crate::{AppConfig, DESKTOPS_KEY, OUTPUT_LAYOUTS_KEY, RawValue, WORKSPACE_LAYOUTS_KEY};

/// The desktops the file remembers. A closed desktop reads like an empty one, so only this limit
/// removes it.
pub const MAX_DESKTOPS: usize = 64;

impl AppConfig {
    /// The number of each remembered desktop. Of two desktops with one number the first counts.
    pub fn desktop_numbers(&self) -> BTreeMap<String, u32> {
        let Some(RawValue::Mapping(stored)) = self.extra.get(DESKTOPS_KEY) else {
            return BTreeMap::new();
        };
        let mut taken = BTreeSet::new();
        stored
            .iter()
            .filter_map(|(desktop, number)| match number {
                RawValue::Integer(number) => {
                    let number = u32::try_from(*number).ok()?;
                    taken.insert(number).then(|| (desktop.clone(), number))
                }
                _ => None,
            })
            .collect()
    }

    /// The numbers under which a layout or a split is stored.
    pub fn stored_workspaces(&self) -> BTreeSet<u32> {
        self.workspace_maps()
            .into_iter()
            .flat_map(BTreeMap::keys)
            .filter_map(|key| number_of(key))
            .collect()
    }

    /// Stores the number of each desktop of `seen`. Over [`MAX_DESKTOPS`] the lowest numbers that
    /// are not in `seen` go, with what is stored under them. Returns whether something changed.
    pub fn remember_desktops(&mut self, seen: &BTreeMap<String, u32>) -> bool {
        let known = self.desktop_numbers();
        if seen.iter().all(|pair| known.get(pair.0) == Some(pair.1)) {
            return false;
        }
        let stored = self
            .extra
            .entry(DESKTOPS_KEY.to_owned())
            .or_insert_with(|| RawValue::Mapping(BTreeMap::new()));
        // A value the user wrote by hand stays as it is.
        let RawValue::Mapping(stored) = stored else {
            return false;
        };
        for (desktop, number) in seen {
            stored.insert(desktop.clone(), RawValue::Integer(i64::from(*number)));
        }
        let mut absent: Vec<_> = known
            .into_iter()
            .filter(|(desktop, _)| !seen.contains_key(desktop))
            .collect();
        absent.sort_unstable_by_key(|(_, number)| *number);
        absent.truncate(stored.len().saturating_sub(MAX_DESKTOPS));
        for (desktop, _) in &absent {
            stored.remove(desktop);
        }
        let gone: BTreeSet<u32> = absent.into_iter().map(|(_, number)| number).collect();
        for map in self.workspace_maps_mut() {
            map.retain(|key, _| number_of(key).is_none_or(|number| !gone.contains(&number)));
        }
        true
    }

    fn workspace_maps(&self) -> Vec<&BTreeMap<String, RawValue>> {
        let mut maps = Vec::new();
        if let Some(RawValue::Mapping(entries)) = self.extra.get(WORKSPACE_LAYOUTS_KEY) {
            maps.push(entries);
        }
        if let Some(RawValue::Mapping(outputs)) = self.extra.get(OUTPUT_LAYOUTS_KEY)
            && let Some(RawValue::Mapping(fields)) = outputs.get(EVERY_OUTPUT)
        {
            maps.extend(fields.iter().filter_map(|(field, lists)| match lists {
                RawValue::Mapping(lists) if is_split_field(field) => Some(lists),
                _ => None,
            }));
        }
        maps
    }

    /// The mappings whose keys start with the number of a workspace.
    pub(super) fn workspace_maps_mut(&mut self) -> Vec<&mut BTreeMap<String, RawValue>> {
        let mut maps = Vec::new();
        for (key, value) in &mut self.extra {
            let RawValue::Mapping(entries) = value else {
                continue;
            };
            if key == WORKSPACE_LAYOUTS_KEY {
                maps.push(entries);
            } else if key == OUTPUT_LAYOUTS_KEY
                && let Some(RawValue::Mapping(fields)) = entries.get_mut(EVERY_OUTPUT)
            {
                maps.extend(fields.iter_mut().filter_map(|(field, lists)| match lists {
                    RawValue::Mapping(lists) if is_split_field(field) => Some(lists),
                    _ => None,
                }));
            }
        }
        maps
    }
}

fn is_split_field(field: &str) -> bool {
    [ENTRY_BSP_SPLITS_FIELD, ENTRY_BSP_FLIPPED_FIELD].contains(&field)
}

/// The number of the key `<number>` or `<number>/<output>`.
fn number_of(key: &str) -> Option<u32> {
    key.split('/').next()?.parse().ok()
}
