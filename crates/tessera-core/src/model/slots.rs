// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout slots and memory: the layout choice and options of each area, what a
//! workspace remembers per output, and the per-area pane rank.

use std::collections::BTreeMap;

use super::focus::FocusHistory;
use super::{OutputId, WorkspaceId};
use crate::layout::{LayoutId, LayoutOptions, WindowId};

/// Whether the active arrangement uses a native layout or a custom JS layout.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum LayoutChoice {
    #[default]
    Native,
    Custom(String),
}

/// Policy-derived key for a slot's layout and options.
///
/// Under [`LayoutMemory::Global`], `workspace` is `None`.
/// Under [`ArrangementMode::Shared`], `output` is `None`.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[non_exhaustive]
pub struct LayoutAddress {
    pub workspace: Option<WorkspaceId>,
    pub output: Option<OutputId>,
}

pub(crate) type LayoutSlot = LayoutAddress;

/// One layout's remembered knobs. `None` output denotes the shared arrangement.
#[derive(Clone, Debug, PartialEq)]
pub struct RememberedLayout {
    pub workspace: WorkspaceId,
    pub output: Option<OutputId>,
    pub layout: LayoutId,
    pub options: LayoutOptions,
}

/// Selected layouts and their knobs on one global workspace.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceLayouts {
    pub shared: OutputLayout,
    pub per_output: BTreeMap<OutputId, OutputLayout>,
}

/// Whether a workspace switch swaps the selected layouts.
///
/// The policy applies to workspace switches, layout selection, and options memory.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum LayoutMemory {
    /// One layout for every workspace: a switch keeps the current layout, its
    /// options and the per-output layouts.
    Global,
    /// Each workspace keeps its own layouts: a switch stashes the ones of the
    /// workspace left and restores the target's, when it has an entry.
    #[default]
    PerWorkspace,
}

/// What arranges a slot. A script always retains its built-in fallback.
#[derive(Clone, Debug, PartialEq)]
enum Selection {
    BuiltIn(LayoutId),
    Custom { key: String, fallback: LayoutId },
}

/// The selection and options stored for one [`LayoutSlot`].
#[derive(Clone, Debug, PartialEq)]
pub struct SlotLayout {
    selection: Selection,
    pub options: LayoutOptions,
}

impl SlotLayout {
    /// Restores a built-in layout or a script with that fallback.
    pub fn new(layout: LayoutId, custom: Option<String>, options: LayoutOptions) -> Self {
        let selection = match custom {
            Some(key) => Selection::Custom {
                key,
                fallback: layout,
            },
            None => Selection::BuiltIn(layout),
        };
        Self { selection, options }
    }

    /// Built-in layout in force or held as the script's fallback.
    pub fn layout(&self) -> LayoutId {
        match self.selection {
            Selection::BuiltIn(layout)
            | Selection::Custom {
                fallback: layout, ..
            } => layout,
        }
    }

    /// Name of the selected script, including when suspended.
    pub fn custom_key(&self) -> Option<&str> {
        match &self.selection {
            Selection::BuiltIn(_) => None,
            Selection::Custom { key, .. } => Some(key),
        }
    }

    /// The choice without its built-in fallback.
    pub fn choice(&self) -> LayoutChoice {
        self.custom_key().map_or(LayoutChoice::Native, |key| {
            LayoutChoice::Custom(key.to_owned())
        })
    }

    /// Selects a script over the current built-in layout or returns to it.
    pub(super) fn choose(&mut self, choice: LayoutChoice) {
        let fallback = self.layout();
        match choice {
            LayoutChoice::Native => self.pick(fallback),
            LayoutChoice::Custom(key) => self.selection = Selection::Custom { key, fallback },
        }
    }

    /// A built-in pick ends any custom layout.
    pub fn pick(&mut self, layout: LayoutId) {
        self.selection = Selection::BuiltIn(layout);
    }
}

impl Default for SlotLayout {
    fn default() -> Self {
        Self::new(LayoutId::DEFAULT, None, LayoutOptions::default())
    }
}

/// Per-`(WorkspaceId, OutputId)` arena state: window rank, layout weights,
/// BSP tree, focus history, previous main window, and per-workspace remembered
/// layout options.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Area {
    pub rank: Vec<WindowId>,
    pub weights: BTreeMap<LayoutId, Vec<u16>>,
    pub bsp: Option<crate::layout::bsp::BspTree>,
    pub focus_history: FocusHistory,
    pub previous_main: Option<WindowId>,
    pub remembered_layouts: Vec<RememberedLayout>,
}

/// The layout each screen left through `select-<layout>`, for toggle-back.
///
/// Keyed by `None` for shared arrangement and `Some(output)` for independent
/// per-output arrangement, never scoped by workspace.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PreviousLayouts(BTreeMap<Option<OutputId>, LayoutId>);

impl PreviousLayouts {
    pub fn get(&self, slot: Option<OutputId>) -> Option<LayoutId> {
        self.0.get(&slot).copied()
    }

    pub fn insert(&mut self, slot: Option<OutputId>, layout: LayoutId) {
        self.0.insert(slot, layout);
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// One output's layout and options, used by independent arrangements.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputLayout {
    pub layout: LayoutId,
    pub options: LayoutOptions,
}

impl Default for OutputLayout {
    fn default() -> Self {
        Self {
            layout: LayoutId::DEFAULT,
            options: LayoutOptions::default(),
        }
    }
}
