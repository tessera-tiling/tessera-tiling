// SPDX-License-Identifier: GPL-3.0-or-later
//! Layouts and layout options remembered per output, outside any workspace.

use std::collections::BTreeMap;

use tessera_core::layout::LayoutId;
use tessera_core::layout::bsp::DEFAULT_SPLIT_RATIO;

use super::bsp::{raw_flips, raw_split_ratios, store_flips, store_splits, stored_lists};
use super::decode::{layout_entry_is_readable, workspace_entry_from_raw};
use super::encode::workspace_entry_to_raw;
use super::entries::WorkspaceLayoutEntry;
use super::{
    ENTRY_BSP_FLIPPED_FIELD, ENTRY_BSP_SPLITS_FIELD, MalformedExtension, OUTPUT_LAYOUTS_MALFORMED,
};
use crate::{AppConfig, OUTPUT_LAYOUTS_KEY, RawValue};

/// The entry of every output: what the shared arrangement uses, and the splits, which belong to
/// a workspace and an output.
pub(super) const EVERY_OUTPUT: &str = "*";

impl AppConfig {
    /// Layouts chosen per output for `IndependentPerOutput`, keyed by the
    /// backend output name (for example `HDMI-1`).
    ///
    /// Entries whose layout key Tessera does not implement are skipped here but
    /// stay in the stored document, so a newer configuration is never damaged
    /// by an older build.
    pub fn output_layouts(&self) -> BTreeMap<String, LayoutId> {
        self.output_layout_entries()
            .into_iter()
            .map(|(output, entry)| (output, entry.layout))
            .collect()
    }

    /// Layout and options per output, in the form of a workspace entry: a plain
    /// layout key means the default options.
    pub fn output_layout_entries(&self) -> BTreeMap<String, WorkspaceLayoutEntry> {
        self.stored_output_entries()
            .filter(|(output, _)| *output != EVERY_OUTPUT)
            .filter_map(|(output, value)| Some((output.clone(), workspace_entry_from_raw(value)?)))
            .collect()
    }

    /// The layout and options of the shared arrangement, when stored.
    pub fn every_output_entry(&self) -> Option<WorkspaceLayoutEntry> {
        workspace_entry_from_raw(self.stored_output_entry(EVERY_OUTPUT)?)
    }

    /// The split positions and line weights stored outside the workspace entries: the workspace,
    /// the key [`Self::bsp_splits`] uses inside a workspace, and the list.
    pub fn every_output_splits(&self) -> Vec<(u32, String, Vec<u16>)> {
        self.every_output_lists(ENTRY_BSP_SPLITS_FIELD, raw_split_ratios)
    }

    /// The flipped splits stored outside the workspace entries, keyed as
    /// [`Self::every_output_splits`].
    pub fn every_output_flips(&self) -> Vec<(u32, String, Vec<bool>)> {
        self.every_output_lists(ENTRY_BSP_FLIPPED_FIELD, raw_flips)
    }

    fn every_output_lists<T>(
        &self,
        field: &str,
        read: impl Fn(&str, &RawValue) -> Option<T>,
    ) -> Vec<(u32, String, T)> {
        let fields = match self.stored_output_entry(EVERY_OUTPUT) {
            Some(RawValue::Mapping(fields)) => Some(fields),
            _ => None,
        };
        let read = |key: &str, value: &RawValue| read(key.split_once('/')?.1, value);
        stored_lists(fields, field, read)
            .filter_map(|(key, list)| {
                let (workspace, output) = key.split_once('/')?;
                Some((workspace.parse().ok()?, output.to_owned(), list))
            })
            .collect()
    }

    /// Records the layout chosen for `output`, touching no other entry and
    /// keeping the valid options it stores.
    ///
    /// Returns whether the stored document changed. An unreadable entry of
    /// `output` itself is never replaced: it is kept as it is and the error
    /// is returned, until the user fixes the file. A stored value that is not
    /// a mapping is malformed in the same way.
    pub fn set_output_layout(
        &mut self,
        output: &str,
        layout: LayoutId,
        custom: Option<String>,
    ) -> Result<bool, MalformedExtension> {
        let current = self
            .stored_output_entry(output)
            .and_then(workspace_entry_from_raw)
            .unwrap_or(WorkspaceLayoutEntry::plain(layout));
        self.set_output_layout_entry(
            output,
            WorkspaceLayoutEntry {
                layout,
                custom,
                ..current
            },
        )
    }

    /// Records layout and options for `output`, as [`Self::set_output_layout`]
    /// records the layout.
    pub fn set_output_layout_entry(
        &mut self,
        output: &str,
        entry: WorkspaceLayoutEntry,
    ) -> Result<bool, MalformedExtension> {
        let entries = self.output_entries_mut()?;
        let previous = entries.get(output);
        if previous.is_some_and(|value| !layout_entry_is_readable(value)) {
            return Err(OUTPUT_LAYOUTS_MALFORMED);
        }
        let value = workspace_entry_to_raw(entry, previous);
        if previous == Some(&value) {
            return Ok(false);
        }
        entries.insert(output.to_owned(), value);
        Ok(true)
    }

    /// Records the layout and options of the shared arrangement. Default options
    /// add no entry, so an untouched main pane leaves the file as it was.
    pub fn set_every_output_entry(
        &mut self,
        entry: WorkspaceLayoutEntry,
    ) -> Result<bool, MalformedExtension> {
        if self.stored_output_entry(EVERY_OUTPUT).is_none()
            && matches!(
                workspace_entry_to_raw(entry.clone(), None),
                RawValue::String(_)
            )
        {
            return Ok(false);
        }
        self.set_output_layout_entry(EVERY_OUTPUT, entry)
    }

    /// Records a list of [`Self::every_output_splits`], as [`Self::set_bsp_splits`]
    /// does inside a workspace entry. `layout` names the shared layout, for
    /// the entry that the first list creates.
    pub fn set_every_output_splits(
        &mut self,
        layout: LayoutId,
        workspace: u32,
        output: &str,
        older: &[String],
        ratios: &[u16],
    ) -> Result<bool, MalformedExtension> {
        let numbered = |output: &str| format!("{workspace}/{output}");
        let older: Vec<_> = older.iter().map(|output| numbered(output)).collect();
        let default = ratios.iter().all(|ratio| *ratio == DEFAULT_SPLIT_RATIO);
        self.edit_every_output(layout, default, |entry, own| {
            store_splits(entry, own, (&numbered(output), &older), ratios)
        })
    }

    /// Records a list of [`Self::every_output_flips`], as [`Self::set_every_output_splits`]
    /// records the positions.
    pub fn set_every_output_flips(
        &mut self,
        layout: LayoutId,
        workspace: u32,
        output: &str,
        older: &[String],
        flips: &[bool],
    ) -> Result<bool, MalformedExtension> {
        let numbered = |output: &str| format!("{workspace}/{output}");
        let older: Vec<_> = older.iter().map(|output| numbered(output)).collect();
        self.edit_every_output(layout, !flips.contains(&true), |entry, own| {
            store_flips(entry, own, (&numbered(output), &older), flips)
        })
    }

    /// Edits the entry of every output with `store`, which gets the layout the entry names. A
    /// `default` list creates no entry.
    fn edit_every_output(
        &mut self,
        layout: LayoutId,
        default: bool,
        store: impl FnOnce(&mut RawValue, LayoutId) -> Result<bool, MalformedExtension>,
    ) -> Result<bool, MalformedExtension> {
        if default && self.stored_output_entry(EVERY_OUTPUT).is_none() {
            return Ok(false);
        }
        let entries = self.output_entries_mut()?;
        let mut entry = entries
            .get(EVERY_OUTPUT)
            .cloned()
            .unwrap_or_else(|| RawValue::String(layout.key().to_owned()));
        let Some(own) = workspace_entry_from_raw(&entry) else {
            return Err(OUTPUT_LAYOUTS_MALFORMED);
        };
        let changed = store(&mut entry, own.layout).map_err(|_| OUTPUT_LAYOUTS_MALFORMED)?;
        if changed {
            entries.insert(EVERY_OUTPUT.to_owned(), entry);
        }
        Ok(changed)
    }

    fn stored_output_entries(&self) -> impl Iterator<Item = (&String, &RawValue)> {
        match self.extra.get(OUTPUT_LAYOUTS_KEY) {
            Some(RawValue::Mapping(entries)) => Some(entries),
            _ => None,
        }
        .into_iter()
        .flatten()
    }

    fn stored_output_entry(&self, output: &str) -> Option<&RawValue> {
        self.stored_output_entries()
            .find_map(|(name, value)| (name == output).then_some(value))
    }

    fn output_entries_mut(
        &mut self,
    ) -> Result<&mut BTreeMap<String, RawValue>, MalformedExtension> {
        match self
            .extra
            .entry(OUTPUT_LAYOUTS_KEY.to_owned())
            .or_insert_with(|| RawValue::Mapping(BTreeMap::new()))
        {
            RawValue::Mapping(entries) => Ok(entries),
            _ => Err(OUTPUT_LAYOUTS_MALFORMED),
        }
    }
}
