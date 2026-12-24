// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout memory: the layout and options each workspace and output use, what is
//! remembered across switches and the configured layout cycle.

use std::sync::Arc;

use super::{
    ArrangementMode, ChosenOverProfile, LayoutChoice, LayoutMemory, LayoutSlot, OutputId,
    OutputLayout, RememberedLayout, Session, SlotLayout, WorkspaceId, WorkspaceLayouts,
};
use crate::error::CoreError;
use crate::geometry::Point;
use crate::layout::{LayoutId, LayoutOptions};
use crate::observed::Window;

impl Session {
    /// What the user has in an exact entry, to save it: without display fallback and without the
    /// layout of a profile.
    pub fn stored_layout(
        &self,
        workspace: Option<WorkspaceId>,
        output: Option<OutputId>,
    ) -> Option<&SlotLayout> {
        self.layouts
            .get(&LayoutSlot { workspace, output })
            .map(SlotLayout::user)
    }

    /// Gives every entry back to the user, when a profile ends or before its layouts are read
    /// again. Returns what the user chose over the profile, for [`Self::keep_over_profile`].
    pub fn end_profile_layouts(&mut self) -> ChosenOverProfile {
        let chosen = self.chosen_over_profile();
        self.layouts.values_mut().for_each(SlotLayout::end_profile);
        self.profile_covers.clear();
        chosen
    }

    /// What the user chose over the layout of the active profile.
    pub fn chosen_over_profile(&self) -> ChosenOverProfile {
        let entries = self.layouts.iter();
        let covers = self.profile_covers.iter();
        ChosenOverProfile {
            slots: entries
                .filter(|(_, entry)| entry.is_over_profile())
                .map(|(slot, _)| *slot)
                .collect(),
            outputs: covers
                .filter(|(_, cover)| cover.is_over_profile())
                .map(|(output, _)| *output)
                .collect(),
        }
    }

    /// Keeps the layout of the active profile away from `chosen` until the profile switches.
    pub fn keep_over_profile(&mut self, chosen: &ChosenOverProfile) {
        let independent = self.policy.arrangement == ArrangementMode::IndependentPerOutput;
        for (slot, entry) in &mut self.layouts {
            let on_output = slot.output.is_some_and(|it| chosen.outputs.contains(&it));
            if chosen.slots.contains(slot) || (independent && on_output) {
                entry.keep_over_profile();
            }
        }
        for output in &chosen.outputs {
            let cover = self.profile_covers.entry(*output).or_default();
            cover.keep_over_profile();
        }
    }

    /// Shows the layout of a profile on `output` alone while all outputs share one layout. It
    /// stays away where the user chose over the profile. Returns whether `output` changed.
    pub fn cover_with_profile_layout(&mut self, output: OutputId, layout: LayoutId) -> bool {
        if self.policy.arrangement != ArrangementMode::Shared {
            return false;
        }
        let mut entries = self.layouts.iter();
        if entries.any(|(slot, entry)| slot.output == Some(output) && entry.is_over_profile()) {
            self.uncover(Some(output));
            return false;
        }
        let shown = self.profile_covers.get(&output);
        if shown.is_some_and(|cover| cover.is_over_profile() || cover.layout() == layout) {
            return false;
        }
        let cover = SlotLayout::new(layout, None, LayoutOptions::default());
        self.profile_covers.insert(output, cover);
        true
    }

    /// What a profile shows on single outputs, also where the user chose over it since.
    pub fn profile_covers(&self) -> &std::collections::BTreeMap<OutputId, SlotLayout> {
        &self.profile_covers
    }

    /// Puts back what [`Self::profile_covers`] held for `output`.
    pub fn restore_profile_cover(&mut self, output: OutputId, cover: Option<SlotLayout>) {
        match cover {
            Some(cover) => self.profile_covers.insert(output, cover),
            None => self.profile_covers.remove(&output),
        };
    }

    /// The layout of a profile in force on `output` alone.
    pub(crate) fn cover(&self, output: Option<OutputId>) -> Option<&SlotLayout> {
        let cover = self.profile_covers.get(&output?)?;
        let shared = self.policy.arrangement == ArrangementMode::Shared;
        (shared && !cover.is_over_profile()).then_some(cover)
    }

    /// A choice without a target supersedes the profile on every output it retiles.
    /// A targeted choice only supersedes the profile on that output.
    pub(crate) fn uncover(&mut self, output: Option<OutputId>) {
        if self.profile_covers.is_empty() {
            return;
        }
        let outputs = output.map_or_else(|| self.tiled_outputs(), |id| vec![id]);
        for id in outputs {
            if let Some(cover) = self.profile_covers.get_mut(&id) {
                cover.keep_over_profile();
            }
        }
    }

    /// The options that a command for `output` changes.
    pub(crate) fn options_mut(&mut self, output: Option<OutputId>) -> &mut LayoutOptions {
        match output.filter(|_| self.cover(output).is_some()) {
            Some(output) => &mut self.profile_covers.entry(output).or_default().options,
            None => &mut self.slot_mut(output).options,
        }
    }

    /// Restore an exact entry, including a monitor hidden by a shared arrangement.
    pub fn store_layout(
        &mut self,
        workspace: Option<WorkspaceId>,
        output: Option<OutputId>,
        entry: SlotLayout,
    ) {
        self.layouts.insert(LayoutSlot { workspace, output }, entry);
    }

    /// Outputs that currently have a work area and are inside the scope.
    ///
    /// Ordered by [`OutputId`], so adapter effects are deterministic.
    pub fn tiled_outputs(&self) -> Vec<OutputId> {
        let mut ids: Vec<OutputId> = self
            .work_areas()
            .keys()
            .copied()
            .filter(|output| self.scope_contains(*output))
            .collect();
        ids.sort();
        ids
    }

    /// Discard temporary layout choices before projecting the first readable configuration.
    pub fn forget_layouts(&mut self) {
        self.layouts.clear();
        self.profile_covers.clear();
        self.global_remembered_layouts.clear();
        self.previous_layouts = Default::default();
    }

    /// Forgets the layouts, splits and line weights of `output`, for another monitor in its place.
    pub fn forget_output(&mut self, output: OutputId) {
        self.layouts.retain(|slot, _| slot.output != Some(output));
        self.profile_covers.remove(&output);
        for (_, area) in self.areas.iter_mut().filter(|((_, of), _)| *of == output) {
            area.weights.clear();
            if let Some(tree) = &mut area.bsp {
                tree.reset_splits();
            }
        }
    }

    /// All remembered layout slots.
    pub fn layouts(&self) -> &std::collections::BTreeMap<LayoutSlot, SlotLayout> {
        &self.layouts
    }

    /// Whether `output`, connected or unplugged since, shows the same windows on every workspace.
    pub fn spans_workspaces(&self, output: OutputId) -> bool {
        self.outputs_on_every_workspace.contains(&output)
    }

    /// The key in [`Session::areas`] of what `output` shows while `workspace` is active. An output
    /// that shows the same windows on every workspace has one arrangement, the one of the first
    /// workspace: a switch leaves it alone, and those of the other workspaces wait untouched.
    pub fn area_key(&self, workspace: WorkspaceId, output: OutputId) -> (WorkspaceId, OutputId) {
        let first = self.workspaces.iter().map(|workspace| workspace.id).min();
        let shared = self.spans_workspaces(output);
        (first.filter(|_| shared).unwrap_or(workspace), output)
    }

    /// The workspace whose layout `output` shows now.
    pub fn live_workspace(&self, output: Option<OutputId>) -> WorkspaceId {
        output.map_or(self.workspace, |output| {
            self.area_key(self.workspace, output).0
        })
    }

    /// Policy-derived [`LayoutSlot`] for `output` on the active workspace.
    pub fn layout_slot(&self, output: Option<OutputId>) -> LayoutSlot {
        let output = match self.policy.arrangement {
            ArrangementMode::Shared => None,
            ArrangementMode::IndependentPerOutput => output,
        };
        let workspace = match self.policy.layout_memory {
            LayoutMemory::Global => None,
            LayoutMemory::PerWorkspace => Some(self.live_workspace(output)),
        };
        LayoutSlot { workspace, output }
    }

    /// Fills the missing workspace layout slots of `to` on a confirmed `PerWorkspace`
    /// switch: from the layout `to` shares when it has one, else from `from`. The layout that a
    /// profile shows on an output of `from` shows there too.
    pub(crate) fn inherit_missing_workspace_slots(&mut self, from: WorkspaceId, to: WorkspaceId) {
        self.layouts
            .entry(LayoutSlot {
                workspace: Some(from),
                output: None,
            })
            .or_default();
        let own = self
            .layouts
            .get(&LayoutSlot {
                workspace: Some(to),
                output: None,
            })
            .cloned();
        let to_inherit: Vec<(LayoutSlot, SlotLayout)> = self
            .layouts
            .iter()
            .filter(|(slot, _)| slot.workspace == Some(from))
            .map(|(slot, layout)| {
                let mut entry = own.as_ref().unwrap_or(layout).clone();
                if layout.shows_profile_layout() {
                    entry = entry.with_profile_layout(layout.layout());
                }
                (
                    LayoutSlot {
                        workspace: Some(to),
                        output: slot.output,
                    },
                    entry,
                )
            })
            .collect();
        for (target, layout) in to_inherit {
            self.layouts.entry(target).or_insert(layout);
        }
    }

    /// The entry of `output`, else the one its workspace shares, without screen padding and
    /// without what a profile shows on `output` alone.
    fn entry_in_force(&self, output: Option<OutputId>) -> SlotLayout {
        let own = self.layout_slot(output);
        let shared = LayoutSlot {
            output: None,
            ..own
        };
        [own, shared, self.layout_slot(None)]
            .iter()
            .find_map(|slot| self.layouts.get(slot))
            .cloned()
            .unwrap_or_default()
    }

    /// The layout in force, including screen padding for a concrete monitor.
    pub fn effective(&self, output: Option<OutputId>) -> SlotLayout {
        let mut entry = self.entry_in_force(output);
        if let Some(cover) = self.cover(output) {
            entry = entry.beneath(cover.clone());
        }
        if let Some(id) = output {
            let builtin = self.output(id).is_some_and(|o| o.builtin);
            entry.options.margins = self.policy.screen_padding.on_output(builtin);
        }
        entry
    }

    /// Write the same slot that the current policy selects for reading.
    pub fn slot_mut(&mut self, output: Option<OutputId>) -> &mut SlotLayout {
        let slot = self.layout_slot(output);
        // Padding is resolved at display time and must not enter stored options.
        let fallback = self.entry_in_force(output);
        self.layouts.entry(slot).or_insert(fallback)
    }

    /// Snapshot of all per-output layouts on `workspace`, or `None` under `Global`
    /// memory.
    pub fn workspace_layout(&self, workspace: WorkspaceId) -> Option<WorkspaceLayouts> {
        if self.policy.layout_memory == LayoutMemory::Global {
            return None;
        }
        let shared_slot = LayoutSlot {
            workspace: Some(workspace),
            output: None,
        };
        let has_any = self
            .layouts
            .keys()
            .any(|slot| slot.workspace == Some(workspace));
        if !has_any {
            return None;
        }
        let shared = self
            .layouts
            .get(&shared_slot)
            .map_or_else(OutputLayout::default, |s| OutputLayout {
                layout: s.layout(),
                options: s.options,
            });
        let per_output = self
            .layouts
            .iter()
            .filter_map(|(slot, s)| {
                if slot.workspace == Some(workspace) {
                    slot.output.map(|out| {
                        (
                            out,
                            OutputLayout {
                                layout: s.layout(),
                                options: s.options,
                            },
                        )
                    })
                } else {
                    None
                }
            })
            .collect();
        Some(WorkspaceLayouts { shared, per_output })
    }

    /// The active layout choice (`Native` or `Custom(key)`) of the slot that
    /// applies to `output`, or `None` when that slot does not exist.
    pub fn layout_choice(&self, output: Option<OutputId>) -> Option<LayoutChoice> {
        if let Some(cover) = self.cover(output) {
            return Some(cover.choice());
        }
        self.layouts
            .get(&self.layout_slot(output))
            .map(SlotLayout::choice)
    }

    /// Script named by this exact slot, including when suspended.
    pub fn custom_layout_key(&self, output: Option<OutputId>) -> Option<&str> {
        if self.cover(output).is_some() {
            return None;
        }
        self.layouts.get(&self.layout_slot(output))?.custom_key()
    }

    /// Sets the active layout choice (`Native` or `Custom(key)`) for `output`.
    pub fn set_layout_choice(&mut self, output: Option<OutputId>, choice: LayoutChoice) {
        match &choice {
            LayoutChoice::Custom(_) => self.uncover(output),
            LayoutChoice::Native if self.cover(output).is_some() => return,
            LayoutChoice::Native => {}
        }
        let scope = self.slot_scope(output);
        self.slot_mut(scope.slot.output).choose(choice);
    }

    /// Keys of the custom layouts the slots name, in force or not, or beneath the layout of a
    /// profile.
    pub fn custom_layout_keys(&self) -> std::collections::BTreeSet<String> {
        self.layouts
            .values()
            .flat_map(|entry| [entry.custom_key(), entry.user().custom_key()])
            .flatten()
            .map(str::to_owned)
            .collect()
    }

    /// Leaves every slot that names the custom layout `key` to its built-in layout.
    pub fn forget_custom_layout(&mut self, key: &str) {
        for entry in self.layouts.values_mut() {
            entry.forget_custom(key);
        }
    }

    /// A screen selected without activating any of its minimized windows
    /// takes precedence over the still-observed active window.
    pub fn focused_output(&self) -> Option<OutputId> {
        if let Some(output) = self.selected_minimized_output() {
            return Some(output);
        }
        if let Some(output) = self
            .active_window
            .and_then(|id| self.window(id))
            .map(Window::output)
        {
            return Some(output);
        }
        let areas = self.work_areas();
        self.focus_choice
            .filter(|output| areas.contains_key(output))
    }

    /// The connected output whose frame holds `point`.
    pub fn output_at(&self, point: Point) -> Option<OutputId> {
        self.outputs
            .iter()
            .find(|output| {
                output
                    .frame
                    .is_some_and(|frame| frame.contains_point(point))
            })
            .map(|output| output.id)
    }

    /// Picks the built-in layout of `output`, honoring the current arrangement mode.
    pub fn set_output_layout(&mut self, output: OutputId, layout: LayoutId) {
        self.uncover(Some(output));
        let scope = self.slot_scope(Some(output));
        self.slot_mut(scope.slot.output).pick(layout);
    }

    /// Stores options for `output`, honoring the current arrangement mode.
    pub fn set_output_options(&mut self, output: OutputId, options: LayoutOptions) {
        *self.options_mut(Some(output)) = options;
    }

    /// Remembers a layout's options in the active memory list (per-workspace in `Area`,
    /// or global at `Session` root).
    pub(crate) fn remember_layout(&mut self, entry: RememberedLayout) {
        let global = self.policy.layout_memory == LayoutMemory::Global;
        let list = if global {
            &mut self.global_remembered_layouts
        } else {
            let area_out = entry.output.unwrap_or(OutputId::new(0));
            &mut self
                .areas
                .entry((entry.workspace, area_out))
                .or_default()
                .remembered_layouts
        };
        if let Some(pos) = list.iter().position(|e| {
            (global || e.workspace == entry.workspace)
                && e.output == entry.output
                && e.layout == entry.layout
        }) {
            list[pos] = entry;
        } else {
            list.push(entry);
        }
    }

    /// Reads remembered options for `(workspace, output, layout)` from the active memory list.
    pub(crate) fn remembered_options(
        &self,
        workspace: WorkspaceId,
        output: Option<OutputId>,
        layout: LayoutId,
    ) -> Option<LayoutOptions> {
        let global = self.policy.layout_memory == LayoutMemory::Global;
        let list = if global {
            &self.global_remembered_layouts
        } else {
            let area_out = output.unwrap_or(OutputId::new(0));
            &self.areas.get(&(workspace, area_out))?.remembered_layouts
        };
        list.iter()
            .find(|e| {
                (global || e.workspace == workspace) && e.output == output && e.layout == layout
            })
            .map(|e| e.options)
    }

    /// Replaces the layout cycle order, rejecting an empty list.
    pub fn set_configured_layouts(&mut self, layouts: Vec<LayoutId>) -> Result<(), CoreError> {
        let mut next = (*self.policy).clone();
        next.set_configured_layouts(layouts)?;
        self.policy = Arc::new(next);
        Ok(())
    }
}
