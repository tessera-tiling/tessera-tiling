// SPDX-License-Identifier: GPL-3.0-or-later
//! BSP split positions, their flips and line weights remembered per output inside a
//! workspace entry.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use tessera_core::layout::bsp::{DEFAULT_SPLIT_RATIO, MAX_SPLIT_RATIO, MIN_SPLIT_RATIO};
use tessera_core::layout::{LayoutId, MAX_WEIGHT, MIN_WEIGHT, weights_are_usable};

use super::encode::{promoted_field, workspace_entry_mut};
use super::{
    ENTRY_BSP_FLIPPED_FIELD, ENTRY_BSP_SPLITS_FIELD, MalformedExtension,
    WORKSPACE_LAYOUTS_MALFORMED,
};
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

/// A stored list of flip flags, one for each split.
pub(super) fn raw_flips(_key: &str, value: &RawValue) -> Option<Vec<bool>> {
    let RawValue::Sequence(items) = value else {
        return None;
    };
    items
        .iter()
        .map(|item| match item {
            RawValue::Bool(flipped) => Some(*flipped),
            _ => None,
        })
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
        stored_lists(
            self.workspace_fields(workspace),
            ENTRY_BSP_SPLITS_FIELD,
            raw_split_ratios,
        )
        .collect()
    }

    /// Which BSP splits a workspace remembers as flipped, per backend output name: one flag
    /// for each split, in the order of [`Self::bsp_splits`]. They live under the
    /// `bsp-flipped` field, by the same rules.
    pub fn bsp_flips(&self, workspace: u32) -> BTreeMap<String, Vec<bool>> {
        stored_lists(
            self.workspace_fields(workspace),
            ENTRY_BSP_FLIPPED_FIELD,
            raw_flips,
        )
        .collect()
    }

    /// Records the BSP split positions of one output inside a workspace,
    /// touching no other output and keeping unknown fields. Unreadable
    /// positions stored for `output` itself are never replaced or forgotten:
    /// they are kept as they are and the error is returned, until the user
    /// fixes the file. Passing only default splits forgets readable ones.
    /// Splits that are all at the default are not stored, so an untouched
    /// tree leaves the file as it was; only while the file has a readable list
    /// under one of the `older` keys of the output they are, because that list
    /// would come back at the next start. The workspace needs a valid entry
    /// first; without one nothing is stored and `Ok(false)` is returned.
    /// Otherwise returns whether the stored document changed. A stored value
    /// that cannot hold the splits (the key, the workspace entry or its
    /// `bsp-splits` field) is malformed: it is kept as it is and the error
    /// is returned.
    pub fn set_bsp_splits(
        &mut self,
        workspace: u32,
        output: &str,
        older: &[String],
        ratios: &[u16],
    ) -> Result<bool, MalformedExtension> {
        let Some((current, layout)) = workspace_entry_mut(&mut self.extra, workspace)? else {
            return Ok(false);
        };
        store_splits(current, layout, (output, older), ratios)
    }

    /// Records the flipped BSP splits of one output inside a workspace, by the rules of
    /// [`Self::set_bsp_splits`]. A list without a flipped split is not stored.
    pub fn set_bsp_flips(
        &mut self,
        workspace: u32,
        output: &str,
        older: &[String],
        flips: &[bool],
    ) -> Result<bool, MalformedExtension> {
        let Some((current, layout)) = workspace_entry_mut(&mut self.extra, workspace)? else {
            return Ok(false);
        };
        store_flips(current, layout, (output, older), flips)
    }
}

/// The readable lists under `field` of an entry, with their keys.
pub(super) fn stored_lists<T>(
    fields: Option<&BTreeMap<String, RawValue>>,
    field: &str,
    read: impl Fn(&str, &RawValue) -> Option<T>,
) -> impl Iterator<Item = (String, T)> {
    match fields.and_then(|fields| fields.get(field)) {
        Some(RawValue::Mapping(lists)) => Some(lists),
        _ => None,
    }
    .into_iter()
    .flatten()
    .filter_map(move |(key, value)| Some((key.clone(), read(key, value)?)))
}

/// Writes `ratios` under `output` in the splits of the entry `current`, whose layout is `layout`:
/// the rules of [`AppConfig::set_bsp_splits`].
pub(super) fn store_splits(
    current: &mut RawValue,
    layout: LayoutId,
    (output, older): (&str, &[String]),
    ratios: &[u16],
) -> Result<bool, MalformedExtension> {
    let chosen = ratios.iter().any(|milli| *milli != DEFAULT_SPLIT_RATIO);
    let value = (chosen || has_list(current, ENTRY_BSP_SPLITS_FIELD, older, raw_split_ratios))
        .then(|| {
            let items = ratios
                .iter()
                .map(|milli| RawValue::Integer(i64::from(*milli)));
            RawValue::Sequence(items.collect())
        });
    let readable = |stored: &RawValue| raw_split_ratios(output, stored).is_some();
    store_list(
        current,
        layout,
        (ENTRY_BSP_SPLITS_FIELD, output),
        value,
        readable,
    )
}

/// [`store_splits`] for the flip flags.
pub(super) fn store_flips(
    current: &mut RawValue,
    layout: LayoutId,
    (output, older): (&str, &[String]),
    flips: &[bool],
) -> Result<bool, MalformedExtension> {
    let value = (flips.contains(&true)
        || has_list(current, ENTRY_BSP_FLIPPED_FIELD, older, raw_flips))
    .then(|| RawValue::Sequence(flips.iter().copied().map(RawValue::Bool).collect()));
    let readable = |stored: &RawValue| raw_flips(output, stored).is_some();
    store_list(
        current,
        layout,
        (ENTRY_BSP_FLIPPED_FIELD, output),
        value,
        readable,
    )
}

/// Whether `field` of the entry `current` has a readable list under one of `keys`.
fn has_list<T>(
    current: &RawValue,
    field: &str,
    keys: &[String],
    read: impl Fn(&str, &RawValue) -> Option<T>,
) -> bool {
    let RawValue::Mapping(fields) = current else {
        return false;
    };
    stored_lists(Some(fields), field, read).any(|(key, _)| keys.contains(&key))
}

/// Writes `value` at `field` and `output` of the entry `current`; `None` forgets what is there.
fn store_list(
    current: &mut RawValue,
    layout: LayoutId,
    (field, output): (&str, &str),
    value: Option<RawValue>,
    readable: impl Fn(&RawValue) -> bool,
) -> Result<bool, MalformedExtension> {
    if let RawValue::Mapping(fields) = &*current
        && let Some(RawValue::Mapping(outputs)) = fields.get(field)
        && outputs.get(output).is_some_and(|stored| !readable(stored))
    {
        return Err(WORKSPACE_LAYOUTS_MALFORMED);
    }
    let Some(value) = value else {
        return forget_list(current, field, output);
    };
    let outputs = promoted_field(current, layout, field)?;
    if outputs.get(output) == Some(&value) {
        return Ok(false);
    }
    outputs.insert(output.to_owned(), value);
    Ok(true)
}

/// Nothing to remember for `output`: only forgets what is stored.
fn forget_list(
    current: &mut RawValue,
    field: &str,
    output: &str,
) -> Result<bool, MalformedExtension> {
    let RawValue::Mapping(fields) = current else {
        return Ok(false);
    };
    let outputs = match fields.get_mut(field) {
        None => return Ok(false),
        Some(RawValue::Mapping(outputs)) => outputs,
        Some(_) => return Err(WORKSPACE_LAYOUTS_MALFORMED),
    };
    if outputs.remove(output).is_none() {
        return Ok(false);
    }
    if outputs.is_empty() {
        fields.remove(field);
    }
    Ok(true)
}
