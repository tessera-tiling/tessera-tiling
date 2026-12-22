// SPDX-License-Identifier: GPL-3.0-or-later
//! Layouts remembered per output, outside any workspace.

use std::collections::BTreeMap;

use tessera_core::layout::LayoutId;

use super::decode::{layout_entry_is_readable, workspace_entry_from_raw};
use super::encode::workspace_entry_to_raw;
use super::{MalformedExtension, OUTPUT_LAYOUTS_MALFORMED, WorkspaceLayoutEntry};
use crate::{AppConfig, OUTPUT_LAYOUTS_KEY, RawValue};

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

    /// [`Self::output_layouts`] with the custom layout of each output. An entry is
    /// a plain layout key, or the mapping form of a workspace entry.
    pub fn output_layout_entries(&self) -> BTreeMap<String, WorkspaceLayoutEntry> {
        match self.extra.get(OUTPUT_LAYOUTS_KEY) {
            Some(RawValue::Mapping(entries)) => entries
                .iter()
                .filter_map(|(output, value)| {
                    Some((output.clone(), workspace_entry_from_raw(value)?))
                })
                .collect(),
            _ => BTreeMap::new(),
        }
    }

    /// Records the layout chosen for `output`, and the custom layout in force
    /// over it, touching no other entry.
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
        let slot = self
            .extra
            .entry(OUTPUT_LAYOUTS_KEY.to_owned())
            .or_insert_with(|| RawValue::Mapping(BTreeMap::new()));
        let RawValue::Mapping(entries) = slot else {
            return Err(OUTPUT_LAYOUTS_MALFORMED);
        };
        let previous = entries.get(output);
        if previous.is_some_and(|value| !layout_entry_is_readable(value)) {
            return Err(OUTPUT_LAYOUTS_MALFORMED);
        }
        let entry = WorkspaceLayoutEntry {
            custom,
            ..WorkspaceLayoutEntry::plain(layout)
        };
        let value = workspace_entry_to_raw(entry, previous);
        if previous == Some(&value) {
            return Ok(false);
        }
        entries.insert(output.to_owned(), value);
        Ok(true)
    }
}
