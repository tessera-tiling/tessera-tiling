// SPDX-License-Identifier: GPL-3.0-or-later
//! BSP split positions and line weights remembered per output inside a
//! workspace entry.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use tessera_core::layout::bsp::{DEFAULT_SPLIT_RATIO, MAX_SPLIT_RATIO, MIN_SPLIT_RATIO};
use tessera_core::layout::{LayoutId, MAX_WEIGHT, MIN_WEIGHT, weights_are_usable};

use super::encode::{promoted_field, workspace_entry_mut};
use super::{ENTRY_BSP_SPLITS_FIELD, MalformedExtension, WORKSPACE_LAYOUTS_MALFORMED};
use crate::{AppConfig, RawValue, WORKSPACE_LAYOUTS_KEY};

/// The range a stored list may hold. Entries are keyed by output name for BSP
/// split positions (thousandths) and by `output:layout` for the line weights
/// of the four-column, grid, column and row layouts.
pub(super) fn stored_range(key: &str) -> RangeInclusive<u16> {
    if key.contains(':') {
        MIN_WEIGHT..=MAX_WEIGHT
    } else {
        MIN_SPLIT_RATIO..=MAX_SPLIT_RATIO
    }
}

/// A stored list of split positions or line weights: integers inside the
/// range of its `key`.
pub(super) fn raw_split_ratios(key: &str, value: &RawValue) -> Option<Vec<u16>> {
    let RawValue::Sequence(items) = value else {
        return None;
    };
    let range = stored_range(key);
    items
        .iter()
        .map(|item| raw_split_ratio(item, &range))
        .collect()
}

fn raw_split_ratio(value: &RawValue, range: &RangeInclusive<u16>) -> Option<u16> {
    let milli = match value {
        RawValue::Integer(milli) => u16::try_from(*milli).ok()?,
        RawValue::Unsigned(milli) => u16::try_from(*milli).ok()?,
        _ => return None,
    };
    range.contains(&milli).then_some(milli)
}

/// Forgets the stored line weights that leave a line a strip. An earlier
/// version stored them when a window took the whole screen, and no drag gives
/// them, so the lines start equal and the next save takes the list out of the
/// file. Unreadable lists stay, as the load reports them.
pub(crate) fn drop_strip_weights(raw: &mut BTreeMap<String, RawValue>) {
    let Some(RawValue::Mapping(workspaces)) = raw.get_mut(WORKSPACE_LAYOUTS_KEY) else {
        return;
    };
    for entry in workspaces.values_mut() {
        let RawValue::Mapping(fields) = entry else {
            continue;
        };
        let Some(RawValue::Mapping(outputs)) = fields.get_mut(ENTRY_BSP_SPLITS_FIELD) else {
            continue;
        };
        let stored = outputs.len();
        outputs.retain(|key, value| {
            !key.contains(':')
                || raw_split_ratios(key, value).is_none_or(|weights| weights_are_usable(&weights))
        });
        if outputs.is_empty() && stored > 0 {
            fields.remove(ENTRY_BSP_SPLITS_FIELD);
        }
    }
}

impl AppConfig {
    /// Positions of the BSP splits a workspace remembers, per backend output
    /// name: thousandths of the area the first side takes, in pre-order of
    /// the tree. They live under the `bsp-splits` field of the workspace
    /// entry; malformed ones are skipped (the load reports them) and stay in
    /// the stored document.
    pub fn bsp_splits(&self, workspace: u32) -> BTreeMap<String, Vec<u16>> {
        let Some(fields) = self.workspace_fields(workspace) else {
            return BTreeMap::new();
        };
        let Some(RawValue::Mapping(outputs)) = fields.get(ENTRY_BSP_SPLITS_FIELD) else {
            return BTreeMap::new();
        };
        outputs
            .iter()
            .filter_map(|(output, value)| Some((output.clone(), raw_split_ratios(output, value)?)))
            .collect()
    }

    /// Records the BSP split positions of one output inside a workspace,
    /// touching no other output and keeping unknown fields. Unreadable
    /// positions stored for `output` itself are never replaced or forgotten:
    /// they are kept as they are and the error is returned, until the user
    /// fixes the file. Passing only default splits forgets readable ones.
    /// Splits that are all at the default are not stored, so an untouched
    /// tree leaves the file as it was. The workspace needs a valid entry
    /// first; without one nothing is stored and `Ok(false)` is returned.
    /// Otherwise returns whether the stored document changed. A stored value
    /// that cannot hold the splits (the key, the workspace entry or its
    /// `bsp-splits` field) is malformed: it is kept as it is and the error
    /// is returned.
    pub fn set_bsp_splits(
        &mut self,
        workspace: u32,
        output: &str,
        ratios: &[u16],
    ) -> Result<bool, MalformedExtension> {
        let Some((current, layout)) = workspace_entry_mut(&mut self.extra, workspace)? else {
            return Ok(false);
        };
        store_splits(current, layout, output, ratios)
    }
}

/// Writes `ratios` under `output` in the splits of the entry `current`, whose layout is `layout`:
/// the rules of [`AppConfig::set_bsp_splits`].
pub(super) fn store_splits(
    current: &mut RawValue,
    layout: LayoutId,
    output: &str,
    ratios: &[u16],
) -> Result<bool, MalformedExtension> {
    if let RawValue::Mapping(fields) = &*current
        && let Some(RawValue::Mapping(outputs)) = fields.get(ENTRY_BSP_SPLITS_FIELD)
        && outputs
            .get(output)
            .is_some_and(|value| raw_split_ratios(output, value).is_none())
    {
        return Err(WORKSPACE_LAYOUTS_MALFORMED);
    }
    if ratios.iter().all(|milli| *milli == DEFAULT_SPLIT_RATIO) {
        return forget_splits(current, output);
    }
    let value = RawValue::Sequence(
        ratios
            .iter()
            .map(|milli| RawValue::Integer(i64::from(*milli)))
            .collect(),
    );
    let outputs = promoted_field(current, layout, ENTRY_BSP_SPLITS_FIELD)?;
    if outputs.get(output) == Some(&value) {
        return Ok(false);
    }
    outputs.insert(output.to_owned(), value);
    Ok(true)
}

/// Nothing to remember for `output`: only forgets what is stored.
fn forget_splits(current: &mut RawValue, output: &str) -> Result<bool, MalformedExtension> {
    let RawValue::Mapping(fields) = current else {
        return Ok(false);
    };
    let outputs = match fields.get_mut(ENTRY_BSP_SPLITS_FIELD) {
        None => return Ok(false),
        Some(RawValue::Mapping(outputs)) => outputs,
        Some(_) => return Err(WORKSPACE_LAYOUTS_MALFORMED),
    };
    if outputs.remove(output).is_none() {
        return Ok(false);
    }
    if outputs.is_empty() {
        fields.remove(ENTRY_BSP_SPLITS_FIELD);
    }
    Ok(true)
}
