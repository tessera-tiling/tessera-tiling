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
///
/// A context profile shows its layout over the one of the user, who gets it back when the profile
/// ends. What is shown is read from the entry, what is saved from [`SlotLayout::user`].
#[derive(Clone, Debug, PartialEq)]
pub struct SlotLayout {
    selection: Selection,
    pub options: LayoutOptions,
    /// The entry of the user while a profile shows its layout.
    beneath: Option<Box<SlotLayout>>,
    /// An explicit choice displaced this profile's pin. Ends at the next switch.
    pub(super) picked_over_profile: bool,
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
        Self {
            selection,
            options,
            beneath: None,
            picked_over_profile: false,
        }
    }

    /// This entry with the layout of a profile shown over what the user has. One that already
    /// shows it stays as it is.
    #[must_use]
    pub fn with_profile_layout(self, layout: LayoutId) -> Self {
        if self.picked_over_profile
            || (self.beneath.is_some() && self.selection == Selection::BuiltIn(layout))
        {
            return self;
        }
        let user = self.without_profile_layout();
        let options = LayoutOptions {
            margins: user.options.margins,
            ..LayoutOptions::default()
        };
        Self {
            beneath: Some(Box::new(user)),
            ..Self::new(layout, None, options)
        }
    }

    /// The entry of the user, without the layout of a profile.
    #[must_use]
    pub fn without_profile_layout(self) -> Self {
        match self.beneath {
            Some(user) => *user,
            None => self,
        }
    }

    /// What the user has here, for everything that is remembered.
    pub fn user(&self) -> &Self {
        self.beneath.as_deref().unwrap_or(self)
    }

    /// Restore the saved options without changing a profile displayed over them.
    pub(crate) fn restore_user_options(&mut self, options: LayoutOptions) {
        match &mut self.beneath {
            Some(user) => user.options = options,
            None => self.options = options,
        }
    }

    /// Whether a profile shows its layout here.
    pub fn shows_profile_layout(&self) -> bool {
        self.beneath.is_some()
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

    /// Whether the user displaced the current profile on this slot.
    pub fn picked_over_profile(&self) -> bool {
        self.picked_over_profile
    }

    /// An explicit script pick has the same lifetime as an explicit built-in pick.
    pub fn pick_custom(&mut self, key: String) {
        let picked = self.shows_profile_layout() || self.picked_over_profile;
        self.choose(LayoutChoice::Custom(key));
        self.picked_over_profile = picked;
    }

    /// Selects a script over the built-in layout of the user or returns to it.
    pub(super) fn choose(&mut self, choice: LayoutChoice) {
        if self.choice() == choice {
            return;
        }
        *self = self.user().clone();
        self.picked_over_profile = false;
        let fallback = self.layout();
        match choice {
            LayoutChoice::Native => self.pick(fallback),
            LayoutChoice::Custom(key) => self.selection = Selection::Custom { key, fallback },
        }
    }

    /// A built-in pick ends any custom layout and the layout of a profile.
    pub fn pick(&mut self, layout: LayoutId) {
        if let Some(user) = self.beneath.take() {
            *self = *user;
            self.picked_over_profile = true;
        }
        self.selection = Selection::BuiltIn(layout);
    }

    /// Leaves the script `key` for its built-in layout, shown or beneath the layout of a profile.
    pub(super) fn forget_custom(&mut self, key: &str) {
        if self.custom_key() == Some(key) {
            self.selection = Selection::BuiltIn(self.layout());
        }
        if let Some(user) = &mut self.beneath {
            user.forget_custom(key);
        }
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
