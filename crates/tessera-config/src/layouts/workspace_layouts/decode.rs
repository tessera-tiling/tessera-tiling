// SPDX-License-Identifier: GPL-3.0-or-later
//! Reading stored layout entries and their options.

use super::entries::WorkspaceLayoutEntry;
use super::{ENTRY_COUNT_FIELD, ENTRY_CUSTOM_FIELD, ENTRY_LAYOUT_FIELD, ENTRY_RATIO_FIELD};
use crate::RawValue;

pub(super) fn raw_ratio(value: &RawValue) -> Option<f64> {
    let RawValue::Float(ratio) = value else {
        return None;
    };
    (tessera_core::commands::MIN_MAIN_RATIO..=tessera_core::commands::MAX_MAIN_RATIO)
        .contains(ratio)
        .then_some(*ratio)
}

pub(super) fn raw_count(value: &RawValue) -> Option<u32> {
    let count = match value {
        RawValue::Integer(count) => u32::try_from(*count).ok()?,
        RawValue::Unsigned(count) => u32::try_from(*count).ok()?,
        _ => return None,
    };
    (count >= 1).then_some(count)
}

pub(super) fn raw_custom(value: &RawValue) -> Option<String> {
    match value {
        RawValue::String(key) => Some(key.clone()),
        _ => None,
    }
}

/// Decodes one workspace layout entry. A plain string is a layout key; a
/// mapping must carry a valid `layout`, and invalid options are dropped.
pub(super) fn workspace_entry_from_raw(value: &RawValue) -> Option<WorkspaceLayoutEntry> {
    match value {
        RawValue::String(key) => Some(WorkspaceLayoutEntry::plain(crate::codec::stored_layout(
            key,
        )?)),
        RawValue::Mapping(fields) => {
            let RawValue::String(key) = fields.get(ENTRY_LAYOUT_FIELD)? else {
                return None;
            };
            Some(WorkspaceLayoutEntry {
                layout: crate::codec::stored_layout(key)?,
                main_pane_ratio: fields.get(ENTRY_RATIO_FIELD).and_then(raw_ratio),
                main_pane_count: fields.get(ENTRY_COUNT_FIELD).and_then(raw_count),
                custom: fields.get(ENTRY_CUSTOM_FIELD).and_then(raw_custom),
            })
        }
        _ => None,
    }
}

pub(super) fn layout_entry_is_readable(value: &RawValue) -> bool {
    let Some(entry) = workspace_entry_from_raw(value) else {
        return false;
    };
    let RawValue::Mapping(fields) = value else {
        return true;
    };
    (entry.main_pane_ratio.is_some() || !fields.contains_key(ENTRY_RATIO_FIELD))
        && (entry.main_pane_count.is_some() || !fields.contains_key(ENTRY_COUNT_FIELD))
        && (entry.custom.is_some() || !fields.contains_key(ENTRY_CUSTOM_FIELD))
}
