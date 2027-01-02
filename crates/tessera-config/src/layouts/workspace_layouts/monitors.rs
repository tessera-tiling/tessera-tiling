// SPDX-License-Identifier: GPL-3.0-or-later
//! Entries that earlier builds stored under another name of the same monitor.

use std::collections::BTreeMap;

use tessera_settings::ProfileOverlay;

use super::bsp::{raw_flips, raw_split_ratios};
use super::decode::workspace_entry_from_raw;
use super::output::EVERY_OUTPUT;
use super::{ENTRY_BSP_FLIPPED_FIELD, ENTRY_BSP_SPLITS_FIELD, ENTRY_OUTPUTS_FIELD};
use crate::{
    AppConfig, LAYOUT_SUGGESTIONS_KEY, OUTPUT_LAYOUTS_KEY, RawValue, WORKSPACE_LAYOUTS_KEY,
};

/// The names of one connected monitor in the file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorNames {
    /// The key it is stored under, then the other names in the order in which they are read.
    pub names: Vec<String>,
    /// The name that is read first while an equal monitor is connected, when it is not the key.
    pub with_handle: Option<String>,
}

type Entries = BTreeMap<String, RawValue>;

/// How the keys of a mapping are made around the name of a monitor, and which values are readable.
#[derive(Clone, Copy)]
struct Form {
    /// `<number>/` comes before the name.
    numbered: bool,
    /// `:<layout>` can come after it.
    layouts: bool,
    readable: fn(&str, &RawValue) -> bool,
}

const LAYOUTS: Form = Form {
    numbered: false,
    layouts: false,
    readable: |_, value| workspace_entry_from_raw(value).is_some(),
};
const SPLITS: Form = Form {
    numbered: false,
    layouts: true,
    readable: |key, value| raw_split_ratios(key, value).is_some(),
};
const FLIPS: Form = Form {
    numbered: false,
    layouts: false,
    readable: |key, value| raw_flips(key, value).is_some(),
};
const DISMISSED: Form = Form {
    numbered: false,
    layouts: false,
    readable: |_, value| matches!(value, RawValue::Sequence(_)),
};

impl Form {
    /// What stands before and after `name` in `key`; `None` when `key` is of another monitor.
    fn around<'a>(&self, key: &'a str, name: &str) -> Option<(&'a str, &'a str)> {
        let start = if self.numbered { key.find('/')? + 1 } else { 0 };
        let (before, rest) = key.split_at(start);
        let after = rest.strip_prefix(name)?;
        (after.is_empty() || self.layouts && after.starts_with(':')).then_some((before, after))
    }

    /// The readable entries under `name`, each with the key it has under `key`.
    fn entries_of(&self, entries: &Entries, name: &str, key: &str) -> Vec<(String, RawValue)> {
        entries
            .iter()
            .filter(|(stored, value)| (self.readable)(stored, value))
            .filter_map(|(stored, value)| {
                let (before, after) = self.around(stored, name)?;
                Some((format!("{before}{key}{after}"), value.clone()))
            })
            .collect()
    }
}

impl AppConfig {
    /// Gives the key of each monitor what the file holds under the first of its other names, where
    /// nothing is stored under the key. Nothing is removed.
    pub fn adopt_monitor_names(&mut self, monitors: &[MonitorNames]) {
        self.each_monitor_mapping(|form, entries| {
            for monitor in monitors {
                let Some((key, older)) = monitor.names.split_first() else {
                    continue;
                };
                for name in older {
                    for (stored, value) in form.entries_of(entries, name, key) {
                        entries.entry(stored).or_insert(value);
                    }
                }
            }
        });
    }

    /// Gives [`MonitorNames::with_handle`] what is stored under the key, where the file has an
    /// entry under another name of the monitor. Beside an equal monitor that entry would be read
    /// before the key, which can belong to the equal one.
    pub fn keep_entries_with_handle(&mut self, monitors: &[MonitorNames]) {
        self.each_monitor_mapping(|form, entries| {
            for monitor in monitors {
                let (Some((key, older)), Some(with_handle)) =
                    (monitor.names.split_first(), &monitor.with_handle)
                else {
                    continue;
                };
                for (stored, value) in form.entries_of(entries, key, with_handle) {
                    let has_older = older.iter().any(|name| {
                        form.entries_of(entries, name, with_handle)
                            .iter()
                            .any(|(other, _)| *other == stored)
                    });
                    if has_older {
                        entries.insert(stored, value);
                    }
                }
            }
        });
    }

    /// Calls `edit` for every mapping that has names of monitors in its keys.
    fn each_monitor_mapping(&mut self, edit: impl Fn(Form, &mut Entries)) {
        let lists = |fields: &mut Entries, numbered: bool| {
            for (field, form) in [
                (ENTRY_BSP_SPLITS_FIELD, SPLITS),
                (ENTRY_BSP_FLIPPED_FIELD, FLIPS),
            ] {
                if let Some(RawValue::Mapping(entries)) = fields.get_mut(field) {
                    edit(Form { numbered, ..form }, entries);
                }
            }
        };
        if let Some(RawValue::Mapping(entries)) = self.extra.get_mut(OUTPUT_LAYOUTS_KEY) {
            edit(LAYOUTS, entries);
            if let Some(RawValue::Mapping(fields)) = entries.get_mut(EVERY_OUTPUT) {
                lists(fields, true);
            }
        }
        if let Some(RawValue::Mapping(workspaces)) = self.extra.get_mut(WORKSPACE_LAYOUTS_KEY) {
            for workspace in workspaces.values_mut() {
                let RawValue::Mapping(fields) = workspace else {
                    continue;
                };
                if let Some(RawValue::Mapping(entries)) = fields.get_mut(ENTRY_OUTPUTS_FIELD) {
                    edit(LAYOUTS, entries);
                }
                lists(fields, false);
            }
        }
        if let Some(RawValue::Mapping(entries)) = self.extra.get_mut(LAYOUT_SUGGESTIONS_KEY) {
            edit(DISMISSED, entries);
        }
    }
}

/// `overlay` with the keys of the connected monitors in place of the names it uses for them. It
/// also sets [`MonitorNames::with_handle`], so [`AppConfig::without_profile`] keeps both out of the
/// file. The name of a monitor that is not connected stays as it is.
pub fn overlay_for_monitors(
    mut overlay: ProfileOverlay,
    monitors: &[MonitorNames],
) -> ProfileOverlay {
    let mut named = std::mem::take(&mut overlay.output_layouts);
    for monitor in monitors {
        if let Some(layout) = monitor.names.iter().find_map(|name| named.get(name)) {
            for key in monitor
                .names
                .first()
                .into_iter()
                .chain(&monitor.with_handle)
            {
                overlay.output_layouts.insert(key.clone(), layout.clone());
            }
        }
    }
    named.retain(|name, _| !monitors.iter().any(|it| it.names.contains(name)));
    overlay.output_layouts.extend(named);
    overlay
}
