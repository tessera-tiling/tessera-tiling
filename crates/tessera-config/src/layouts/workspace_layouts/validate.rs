// SPDX-License-Identifier: GPL-3.0-or-later
//! Judging stored workspace layout entries for the load diagnostic.

use std::collections::BTreeMap;

use super::bsp::{raw_flips, raw_split_ratios, stored_range};
use super::decode::{raw_count, raw_custom, raw_ratio};
use super::{
    ENTRY_BSP_FLIPPED_FIELD, ENTRY_BSP_SPLITS_FIELD, ENTRY_COUNT_FIELD, ENTRY_CUSTOM_FIELD,
    ENTRY_LAYOUT_FIELD, ENTRY_OUTPUTS_FIELD, ENTRY_RATIO_FIELD, LayoutProblem, LayoutReason,
};
use crate::{RawValue, ValueError, WORKSPACE_LAYOUTS_KEY};

/// Names the first stored workspace entry that cannot be read, for the load
/// diagnostic, or `Ok` when every entry is valid.
pub(crate) fn validate(entries: &BTreeMap<String, RawValue>) -> Result<(), ValueError> {
    for (workspace, entry) in entries {
        let problem = if workspace.parse::<u32>().is_err() {
            Some(LayoutProblem::new(LayoutReason::WorkspaceIndexNotNumber))
        } else {
            workspace_entry_problem(entry)
        };
        if let Some(problem) = problem {
            return Err(ValueError::WorkspaceLayout(problem.in_workspace(workspace)));
        }
    }
    Ok(())
}

/// Paths of the fields on valid workspace entries (and their per-output
/// entries) this version does not read. Entries that cannot be read already
/// have their own diagnostic, and every field is kept on save either way.
pub(crate) fn unsupported_fields(entries: &BTreeMap<String, RawValue>) -> Vec<String> {
    let mut paths = Vec::new();
    for (workspace, entry) in entries {
        let RawValue::Mapping(fields) = entry else {
            continue;
        };
        if workspace.parse::<u32>().is_err() || workspace_entry_problem(entry).is_some() {
            continue;
        }
        let base = format!("{WORKSPACE_LAYOUTS_KEY}[{workspace}]");
        let known = [
            ENTRY_LAYOUT_FIELD,
            ENTRY_RATIO_FIELD,
            ENTRY_COUNT_FIELD,
            ENTRY_CUSTOM_FIELD,
            ENTRY_OUTPUTS_FIELD,
            ENTRY_BSP_SPLITS_FIELD,
            ENTRY_BSP_FLIPPED_FIELD,
        ];
        paths.extend(
            fields
                .keys()
                .filter(|key| !known.contains(&key.as_str()))
                .map(|key| format!("{base}.{key}")),
        );
        if let Some(RawValue::Mapping(outputs)) = fields.get(ENTRY_OUTPUTS_FIELD) {
            for (output, entry) in outputs {
                let RawValue::Mapping(fields) = entry else {
                    continue;
                };
                paths.extend(
                    fields
                        .keys()
                        .filter(|key| {
                            ![
                                ENTRY_LAYOUT_FIELD,
                                ENTRY_RATIO_FIELD,
                                ENTRY_COUNT_FIELD,
                                ENTRY_CUSTOM_FIELD,
                            ]
                            .contains(&key.as_str())
                        })
                        .map(|key| format!("{base}.{ENTRY_OUTPUTS_FIELD}.{output}.{key}")),
                );
            }
        }
    }
    paths
}

/// Names what is wrong with a stored workspace entry, including its per-output
/// entries, or `None` when it is fully valid.
fn workspace_entry_problem(value: &RawValue) -> Option<LayoutProblem> {
    layout_entry_problem(value)
        .map(LayoutProblem::new)
        .or_else(|| {
            let RawValue::Mapping(fields) = value else {
                return None;
            };
            splits_problem(fields)
                .or_else(|| flips_problem(fields))
                .or_else(|| outputs_problem(fields))
        })
}

fn splits_problem(fields: &BTreeMap<String, RawValue>) -> Option<LayoutProblem> {
    let splits = fields.get(ENTRY_BSP_SPLITS_FIELD)?;
    let RawValue::Mapping(outputs) = splits else {
        return Some(
            LayoutProblem::new(LayoutReason::SplitsNotMapping {
                got: splits.clone(),
            })
            .within(&[ENTRY_BSP_SPLITS_FIELD]),
        );
    };
    let (output, bad) = outputs
        .iter()
        .find(|(key, positions)| raw_split_ratios(key, positions).is_none())?;
    let range = stored_range(output);
    Some(
        LayoutProblem::new(LayoutReason::SplitsOutOfRange {
            low: *range.start(),
            high: *range.end(),
            got: bad.clone(),
        })
        .within(&[ENTRY_BSP_SPLITS_FIELD, output]),
    )
}

fn flips_problem(fields: &BTreeMap<String, RawValue>) -> Option<LayoutProblem> {
    let flips = fields.get(ENTRY_BSP_FLIPPED_FIELD)?;
    let problem =
        |got: &RawValue| LayoutProblem::new(LayoutReason::FlipsUnreadable { got: got.clone() });
    let RawValue::Mapping(outputs) = flips else {
        return Some(problem(flips).within(&[ENTRY_BSP_FLIPPED_FIELD]));
    };
    let (output, bad) = outputs
        .iter()
        .find(|(key, flags)| raw_flips(key, flags).is_none())?;
    Some(problem(bad).within(&[ENTRY_BSP_FLIPPED_FIELD, output]))
}

fn outputs_problem(fields: &BTreeMap<String, RawValue>) -> Option<LayoutProblem> {
    match fields.get(ENTRY_OUTPUTS_FIELD)? {
        RawValue::Mapping(outputs) => outputs.iter().find_map(|(output, entry)| {
            layout_entry_problem(entry)
                .map(|reason| LayoutProblem::new(reason).within(&[ENTRY_OUTPUTS_FIELD, output]))
        }),
        other => Some(
            LayoutProblem::new(LayoutReason::OutputsNotMapping { got: other.clone() })
                .within(&[ENTRY_OUTPUTS_FIELD]),
        ),
    }
}

/// Names what is wrong with one layout key or layout mapping.
fn layout_entry_problem(value: &RawValue) -> Option<LayoutReason> {
    match value {
        RawValue::String(key) => {
            crate::codec::stored_layout(key)
                .is_none()
                .then(|| LayoutReason::UnknownLayout {
                    layout: key.clone(),
                })
        }
        RawValue::Mapping(fields) => {
            match fields.get(ENTRY_LAYOUT_FIELD) {
                Some(RawValue::String(key)) if crate::codec::stored_layout(key).is_some() => {}
                _ => return Some(LayoutReason::LayoutMissing),
            }
            if let Some(ratio) = fields.get(ENTRY_RATIO_FIELD)
                && raw_ratio(ratio).is_none()
            {
                return Some(LayoutReason::RatioOutOfRange { got: ratio.clone() });
            }
            if let Some(count) = fields.get(ENTRY_COUNT_FIELD)
                && raw_count(count).is_none()
            {
                return Some(LayoutReason::CountBelowOne { got: count.clone() });
            }
            if let Some(custom) = fields.get(ENTRY_CUSTOM_FIELD)
                && raw_custom(custom).is_none()
            {
                return Some(LayoutReason::NotKeyOrMapping {
                    got: custom.clone(),
                });
            }
            None
        }
        other => Some(LayoutReason::NotKeyOrMapping { got: other.clone() }),
    }
}
