// SPDX-License-Identifier: GPL-3.0-or-later
//! Writing layout entries back, and the one descent every in-place edit of a
//! workspace entry shares.

use std::collections::BTreeMap;

use tessera_core::layout::{LayoutId, LayoutOptions};

use super::decode::workspace_entry_from_raw;
use super::entries::WorkspaceLayoutEntry;
use super::{
    ENTRY_COUNT_FIELD, ENTRY_CUSTOM_FIELD, ENTRY_LAYOUT_FIELD, ENTRY_RATIO_FIELD,
    MalformedExtension, WORKSPACE_LAYOUTS_MALFORMED,
};
use crate::{RawValue, WORKSPACE_LAYOUTS_KEY};

/// The stored entry of `workspace` and the layout it names, or `None` when
/// there is no such entry. A stored value that cannot hold a readable entry
/// (the extension itself, or the entry) is malformed and left alone.
pub(super) fn workspace_entry_mut(
    extra: &mut BTreeMap<String, RawValue>,
    workspace: u32,
) -> Result<Option<(&mut RawValue, LayoutId)>, MalformedExtension> {
    let Some(stored) = extra.get_mut(WORKSPACE_LAYOUTS_KEY) else {
        return Ok(None);
    };
    let RawValue::Mapping(entries) = stored else {
        return Err(WORKSPACE_LAYOUTS_MALFORMED);
    };
    let Some(current) = entries.get_mut(&workspace.to_string()) else {
        return Ok(None);
    };
    let Some(own) = workspace_entry_from_raw(current) else {
        return Err(WORKSPACE_LAYOUTS_MALFORMED);
    };
    Ok(Some((current, own.layout)))
}

/// The mapping stored under `field` of a workspace entry, created when absent.
/// A plain layout-key entry grows into the mapping form first, keeping its
/// layout; a `field` that is not a mapping is malformed and left alone.
pub(super) fn promoted_field<'a>(
    current: &'a mut RawValue,
    layout: LayoutId,
    field: &str,
) -> Result<&'a mut BTreeMap<String, RawValue>, MalformedExtension> {
    promote_to_mapping(current, layout);
    let RawValue::Mapping(fields) = current else {
        return Err(WORKSPACE_LAYOUTS_MALFORMED);
    };
    let slot = fields
        .entry(field.to_owned())
        .or_insert_with(|| RawValue::Mapping(BTreeMap::new()));
    let RawValue::Mapping(inner) = slot else {
        return Err(WORKSPACE_LAYOUTS_MALFORMED);
    };
    Ok(inner)
}

/// Turns a plain layout-key entry into the mapping form, keeping its layout.
fn promote_to_mapping(current: &mut RawValue, layout: LayoutId) {
    if !matches!(current, RawValue::Mapping(_)) {
        *current = RawValue::Mapping(BTreeMap::from([(
            ENTRY_LAYOUT_FIELD.to_owned(),
            RawValue::String(layout.key().to_owned()),
        )]));
    }
}

/// Encodes an entry. Options equal to the defaults are omitted, and an entry
/// with nothing left to say is the plain layout key. Unknown fields of the
/// previous mapping entry are kept, so they are never discarded.
pub(super) fn workspace_entry_to_raw(
    entry: WorkspaceLayoutEntry,
    previous: Option<&RawValue>,
) -> RawValue {
    let defaults = LayoutOptions::default();
    let ratio = entry
        .main_pane_ratio
        .filter(|ratio| *ratio != defaults.main_pane_ratio);
    let count = entry.main_pane_count.filter(|count| {
        !usize::try_from(*count).is_ok_and(|count| count == defaults.main_pane_count)
    });
    let mut fields = match previous {
        Some(RawValue::Mapping(fields)) => fields.clone(),
        _ => BTreeMap::new(),
    };
    fields.remove(ENTRY_LAYOUT_FIELD);
    fields.remove(ENTRY_RATIO_FIELD);
    fields.remove(ENTRY_COUNT_FIELD);
    fields.remove(ENTRY_CUSTOM_FIELD);
    if fields.is_empty() && ratio.is_none() && count.is_none() && entry.custom.is_none() {
        return RawValue::String(entry.layout.key().to_owned());
    }
    fields.insert(
        ENTRY_LAYOUT_FIELD.to_owned(),
        RawValue::String(entry.layout.key().to_owned()),
    );
    if let Some(ratio) = ratio {
        fields.insert(ENTRY_RATIO_FIELD.to_owned(), RawValue::Float(ratio));
    }
    if let Some(count) = count {
        fields.insert(
            ENTRY_COUNT_FIELD.to_owned(),
            RawValue::Integer(i64::from(count)),
        );
    }
    if let Some(custom) = entry.custom {
        fields.insert(ENTRY_CUSTOM_FIELD.to_owned(), RawValue::String(custom));
    }
    RawValue::Mapping(fields)
}
