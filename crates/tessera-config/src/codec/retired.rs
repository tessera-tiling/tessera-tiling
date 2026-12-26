// SPDX-License-Identifier: GPL-3.0-or-later
//! Retired spellings of stored values.
//!
//! A layout or shortcut that Tessera renamed keeps loading under its old
//! spelling: the stored value reads as its replacement without a diagnostic,
//! and the decoded document already holds the new spelling, so the next save
//! writes it. Only stored values are read this way; runtime inputs (command
//! line, MCP, IPC) take the current spellings alone.

use std::collections::BTreeMap;

use tessera_core::actions::ids::SELECT_MAXIMIZED_LAYOUT;
use tessera_core::layout::LayoutId;

use crate::preferences::ACTIVE_LAYOUT_KEY;
use crate::{OUTPUT_LAYOUTS_KEY, PRESETS_KEY, RawValue, WORKSPACE_LAYOUTS_KEY};

/// Layout keys Tessera no longer has, with the layout each one now reads as.
pub(crate) const RETIRED_LAYOUT_KEYS: &[(&str, LayoutId)] = &[("fullscreen", LayoutId::Maximized)];

/// Shortcut keys Tessera renamed, with the key each one now reads as.
pub(crate) const RETIRED_BINDING_KEYS: &[(&str, &str)] =
    &[("select-fullscreen-layout", SELECT_MAXIMIZED_LAYOUT)];

/// The configuration key whose sequence is the layout cycle.
const LAYOUTS_KEY: &str = "layouts";
/// The field naming the layout of a workspace entry or a preset.
const LAYOUT_FIELD: &str = "layout";
/// The field holding the per-output entries of a workspace entry.
const OUTPUTS_FIELD: &str = "outputs";

fn retired_layout(key: &str) -> Option<LayoutId> {
    RETIRED_LAYOUT_KEYS
        .iter()
        .find(|(retired, _)| *retired == key)
        .map(|(_, layout)| *layout)
}

/// The layout a stored layout key reads as: a retired key reads as its
/// replacement, any other key as the layout it names.
pub(crate) fn stored_layout(key: &str) -> Option<LayoutId> {
    retired_layout(key).or_else(|| LayoutId::from_key(key))
}

/// Whether the stored value of the known key `key` spells a retired layout.
/// Such a value differs from what it means, so a save must write it again.
pub(crate) fn holds_retired_spelling(key: &str, value: &RawValue) -> bool {
    key == LAYOUTS_KEY
        && matches!(value, RawValue::Sequence(items) if items.iter().any(
            |item| matches!(item, RawValue::String(layout) if retired_layout(layout).is_some())
        ))
}

/// Drops the retired keys of the stored document `raw` and rewrites every retired
/// spelling to its replacement. A renamed shortcut key moves to its new key, unless the
/// document also has the new key, whose value wins.
pub(crate) fn migrate_retired(raw: &mut BTreeMap<String, RawValue>) {
    raw.retain(|key, _| !crate::is_retired_key(key));
    for (retired, current) in RETIRED_BINDING_KEYS {
        if let Some(value) = raw.remove(*retired) {
            raw.entry((*current).to_owned()).or_insert(value);
        }
    }
    if let Some(value) = raw.get_mut(ACTIVE_LAYOUT_KEY) {
        rewrite_layout(value);
    }
    if let Some(RawValue::Mapping(outputs)) = raw.get_mut(OUTPUT_LAYOUTS_KEY) {
        outputs.values_mut().for_each(rewrite_entry);
    }
    if let Some(RawValue::Mapping(workspaces)) = raw.get_mut(WORKSPACE_LAYOUTS_KEY) {
        for entry in workspaces.values_mut() {
            rewrite_entry(entry);
            if let RawValue::Mapping(fields) = entry
                && let Some(RawValue::Mapping(outputs)) = fields.get_mut(OUTPUTS_FIELD)
            {
                outputs.values_mut().for_each(rewrite_entry);
            }
        }
    }
    if let Some(RawValue::Mapping(presets)) = raw.get_mut(PRESETS_KEY) {
        presets.values_mut().for_each(rewrite_entry);
    }
}

/// Rewrites a layout entry: a plain layout key, or a mapping whose `layout`
/// field is one.
fn rewrite_entry(value: &mut RawValue) {
    match value {
        RawValue::Mapping(fields) => {
            if let Some(layout) = fields.get_mut(LAYOUT_FIELD) {
                rewrite_layout(layout);
            }
        }
        other => rewrite_layout(other),
    }
}

fn rewrite_layout(value: &mut RawValue) {
    if let RawValue::String(key) = value
        && let Some(layout) = retired_layout(key)
    {
        layout.key().clone_into(key);
    }
}
