// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout and layout options remembered per global workspace, and per output
//! inside a workspace.

use std::collections::BTreeMap;

use tessera_core::layout::LayoutId;

use super::decode::{layout_entry_is_readable, workspace_entry_from_raw};
use super::encode::{promoted_field, workspace_entry_mut, workspace_entry_to_raw};
use super::{ENTRY_OUTPUTS_FIELD, MalformedExtension, WORKSPACE_LAYOUTS_MALFORMED};
use crate::{AppConfig, RawValue, WORKSPACE_LAYOUTS_KEY};

/// Layout and layout options remembered for one global workspace.
///
/// Stored under [`WORKSPACE_LAYOUTS_KEY`] either as a plain layout key
/// (`1: tall`, the original form) or as a mapping with `layout`,
/// `main-pane-ratio`, `main-pane-count` and `custom-layout`. `None` options
/// mean "the default".
/// The mapping may also carry `outputs`, the same form per output name (see
/// [`AppConfig::workspace_output_layout_entries`]).
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceLayoutEntry {
    /// Layout selected on the workspace.
    pub layout: LayoutId,
    /// Share of the area given to the main pane, when not the default.
    pub main_pane_ratio: Option<f64>,
    /// Number of windows in the main pane, when not the default.
    pub main_pane_count: Option<u32>,
    /// Key of the custom layout in force; `layout` is what the workspace falls
    /// back to without it.
    pub custom: Option<String>,
}

impl WorkspaceLayoutEntry {
    /// An entry that sets only the layout; every option is the default.
    #[must_use]
    pub const fn plain(layout: LayoutId) -> Self {
        Self {
            layout,
            main_pane_ratio: None,
            main_pane_count: None,
            custom: None,
        }
    }
}

impl AppConfig {
    /// Layout selections keyed by the zero-based global workspace index.
    pub fn workspace_layouts(&self) -> BTreeMap<u32, LayoutId> {
        self.workspace_layout_entries()
            .into_iter()
            .map(|(workspace, entry)| (workspace, entry.layout))
            .collect()
    }

    /// Layout and options remembered per zero-based global workspace
    /// index. Entries are either a plain layout key (`1: tall`) or a mapping
    /// with `layout`, `main-pane-ratio`, `main-pane-count` and `outputs`;
    /// options that are out of range are ignored (the load reports them).
    pub fn workspace_layout_entries(&self) -> BTreeMap<u32, WorkspaceLayoutEntry> {
        match self.extra.get(WORKSPACE_LAYOUTS_KEY) {
            Some(RawValue::Mapping(entries)) => entries
                .iter()
                .filter_map(|(workspace, value)| {
                    Some((workspace.parse().ok()?, workspace_entry_from_raw(value)?))
                })
                .collect(),
            _ => BTreeMap::new(),
        }
    }

    /// Records the selected layout for a workspace, keeping the valid options
    /// it stores. An unreadable entry of that workspace is never replaced
    /// (see [`Self::set_workspace_layout_entry`]). The fields of a mapping
    /// entry other than `layout`, `main-pane-ratio` and `main-pane-count` are
    /// kept. A malformed top-level value is kept and the error is returned.
    pub fn set_workspace_layout(
        &mut self,
        workspace: u32,
        layout: LayoutId,
    ) -> Result<bool, MalformedExtension> {
        let current = self
            .workspace_layout_entries()
            .get(&workspace)
            .cloned()
            .unwrap_or(WorkspaceLayoutEntry::plain(layout));
        self.set_workspace_layout_entry(workspace, WorkspaceLayoutEntry { layout, ..current })
    }

    /// Records layout and options for a workspace. Options equal to the
    /// defaults (or invalid) are not stored, so an untouched workspace keeps
    /// the plain layout-key form. An unreadable entry of `workspace` is never
    /// replaced: it is kept as it is and the error is returned, until the
    /// user fixes the file. The fields of an existing readable mapping entry
    /// other than `layout`, `main-pane-ratio`, `main-pane-count` and
    /// `custom-layout` (unknown ones, `outputs`, `bsp-splits`, `bsp-flipped`) are kept. A stored
    /// `tessera-workspace-layouts` that is not a mapping is malformed: it is
    /// kept as it is, nothing is stored and the error is returned. Otherwise
    /// returns whether the stored document changed.
    pub fn set_workspace_layout_entry(
        &mut self,
        workspace: u32,
        entry: WorkspaceLayoutEntry,
    ) -> Result<bool, MalformedExtension> {
        let slot = self
            .extra
            .entry(WORKSPACE_LAYOUTS_KEY.to_owned())
            .or_insert_with(|| RawValue::Mapping(BTreeMap::new()));
        let RawValue::Mapping(entries) = slot else {
            return Err(WORKSPACE_LAYOUTS_MALFORMED);
        };
        let key = workspace.to_string();
        let previous = entries.get(&key);
        if previous.is_some_and(|value| !layout_entry_is_readable(value)) {
            return Err(WORKSPACE_LAYOUTS_MALFORMED);
        }
        let value = workspace_entry_to_raw(entry, previous);
        if previous == Some(&value) {
            return Ok(false);
        }
        entries.insert(key, value);
        Ok(true)
    }

    /// The stored fields of a workspace's mapping entry, when it has one.
    pub(super) fn workspace_fields(&self, workspace: u32) -> Option<&BTreeMap<String, RawValue>> {
        let Some(RawValue::Mapping(entries)) = self.extra.get(WORKSPACE_LAYOUTS_KEY) else {
            return None;
        };
        let Some(RawValue::Mapping(fields)) = entries.get(&workspace.to_string()) else {
            return None;
        };
        Some(fields)
    }

    /// Layouts and options a workspace remembers per output, keyed by the
    /// backend output name as in [`Self::output_layouts`]. They live under the
    /// `outputs` field of the workspace entry and use the workspace entry
    /// form; invalid ones are skipped (the load reports them).
    pub fn workspace_output_layout_entries(
        &self,
        workspace: u32,
    ) -> BTreeMap<String, WorkspaceLayoutEntry> {
        let Some(fields) = self.workspace_fields(workspace) else {
            return BTreeMap::new();
        };
        let Some(RawValue::Mapping(outputs)) = fields.get(ENTRY_OUTPUTS_FIELD) else {
            return BTreeMap::new();
        };
        outputs
            .iter()
            .filter_map(|(output, value)| Some((output.clone(), workspace_entry_from_raw(value)?)))
            .collect()
    }

    /// Records layout and options of one output inside a workspace, touching
    /// no other output and keeping unknown fields. An unreadable entry of
    /// `output` itself is never replaced: it is kept as it is and the error
    /// is returned, until the user fixes the file. The workspace needs a
    /// valid entry first (its own layout); without one nothing is stored and
    /// `Ok(false)` is returned. A plain entry grows into the mapping form. A
    /// stored value that cannot hold the output (the key, the workspace
    /// entry or its `outputs` field) is malformed: it is kept as it is and
    /// the error is returned.
    pub fn set_workspace_output_layout_entry(
        &mut self,
        workspace: u32,
        output: &str,
        entry: WorkspaceLayoutEntry,
    ) -> Result<bool, MalformedExtension> {
        let Some((current, layout)) = workspace_entry_mut(&mut self.extra, workspace)? else {
            return Ok(false);
        };
        let outputs = promoted_field(current, layout, ENTRY_OUTPUTS_FIELD)?;
        let previous = outputs.get(output);
        if previous.is_some_and(|value| !layout_entry_is_readable(value)) {
            return Err(WORKSPACE_LAYOUTS_MALFORMED);
        }
        let value = workspace_entry_to_raw(entry, previous);
        if previous == Some(&value) {
            return Ok(false);
        }
        outputs.insert(output.to_owned(), value);
        Ok(true)
    }
}
