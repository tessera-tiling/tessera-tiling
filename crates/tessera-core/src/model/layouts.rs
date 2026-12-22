// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout memory: the layout and options each workspace and output use, what is
//! remembered across switches and the configured layout cycle.

use std::sync::Arc;

use super::{
    ArrangementMode, LayoutChoice, LayoutMemory, LayoutSlot, OutputId, OutputLayout,
    RememberedLayout, Session, SlotLayout, WorkspaceId, WorkspaceLayouts,
};
use crate::error::CoreError;
use crate::geometry::Point;
use crate::layout::{LayoutId, LayoutOptions};
use crate::observed::Window;

impl Session {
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

    /// Every remembered layout entry, keyed by slot.
    pub fn layouts(&self) -> &std::collections::BTreeMap<LayoutSlot, SlotLayout> {
        &self.layouts
    }

    /// Policy-derived [`LayoutSlot`] for `output` on the active workspace.
    pub fn layout_slot(&self, output: Option<OutputId>) -> LayoutSlot {
        let workspace = match self.policy.layout_memory {
            LayoutMemory::Global => None,
            LayoutMemory::PerWorkspace => Some(self.workspace),
        };
        let output = match self.policy.arrangement {
            ArrangementMode::Shared => None,
            ArrangementMode::IndependentPerOutput => output,
        };
        LayoutSlot { workspace, output }
    }

    /// Fills the missing workspace layout slots of `to` on a confirmed `PerWorkspace`
    /// switch: from the layout `to` shares when it has one, else from `from`.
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
                (
                    LayoutSlot {
                        workspace: Some(to),
                        output: slot.output,
                    },
                    own.as_ref().unwrap_or(layout).clone(),
                )
            })
            .collect();
        for (target, layout) in to_inherit {
            self.layouts.entry(target).or_insert(layout);
        }
    }

    /// The shared layout and options, also the fallback of an output that has
    /// no independent entry.
    pub fn shared_layout(&self) -> OutputLayout {
        let slot = LayoutSlot {
            workspace: match self.policy.layout_memory {
                LayoutMemory::Global => None,
                LayoutMemory::PerWorkspace => Some(self.workspace),
            },
            output: None,
        };
        self.layouts
            .get(&slot)
            .map_or_else(OutputLayout::default, |s| OutputLayout {
                layout: s.layout,
                options: s.options,
            })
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
                layout: s.layout,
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
                                layout: s.layout,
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

    /// The layout and options of the slot that applies to `output`, or `None`
    /// when that slot does not exist.
    pub fn output_layout(&self, output: OutputId) -> Option<OutputLayout> {
        self.layouts
            .get(&self.layout_slot(Some(output)))
            .map(|s| OutputLayout {
                layout: s.layout,
                options: s.options,
            })
    }

    /// The active layout choice (`Native` or `Custom(key)`) of the slot that
    /// applies to `output`, or `None` when that slot does not exist.
    pub fn layout_choice(&self, output: Option<OutputId>) -> Option<&LayoutChoice> {
        self.layouts
            .get(&self.layout_slot(output))
            .map(|entry| &entry.choice)
    }

    /// Sets the active layout choice (`Native` or `Custom(key)`) for `output`.
    pub fn set_layout_choice(&mut self, output: Option<OutputId>, choice: LayoutChoice) {
        let scope = self.slot_scope(output);
        self.ensure_slot(&scope).choice = choice;
    }

    /// Keys of the custom layouts the slots name, in force or not.
    pub fn custom_layout_keys(&self) -> std::collections::BTreeSet<String> {
        self.layouts
            .values()
            .filter_map(|entry| match &entry.choice {
                LayoutChoice::Custom(key) => Some(key.clone()),
                LayoutChoice::Native => None,
            })
            .collect()
    }

    /// Leaves every slot that names the custom layout `key` to its built-in layout.
    pub fn forget_custom_layout(&mut self, key: &str) {
        for entry in self.layouts.values_mut() {
            if matches!(&entry.choice, LayoutChoice::Custom(named) if named == key) {
                entry.choice = LayoutChoice::Native;
            }
        }
    }

    /// The output the session considers focused: the active window's output
    /// first, then `focus_choice` when there is no active window.
    pub fn focused_output(&self) -> Option<OutputId> {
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

    /// The output a layout command acts on: the one holding the pointer while
    /// focus follows the mouse and the pointer is known, else the focused one.
    pub fn layout_command_output(&self, pointer: Option<Point>) -> Option<OutputId> {
        let under_pointer = pointer
            .filter(|_| self.policy.focus_follows_mouse)
            .and_then(|point| self.output_at(point));
        under_pointer.or_else(|| self.focused_output())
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

    /// The layout and options in force where the user is: the focused
    /// output's, or the shared ones when no output is focused.
    pub fn focused_layout(&self) -> OutputLayout {
        self.focused_output().map_or_else(
            || self.shared_layout(),
            |output| self.output_layout(output).unwrap_or_default(),
        )
    }

    /// The options that apply to `output`, with the screen padding resolved.
    ///
    /// The built-in output drops the configured padding when the
    /// `disable-padding-on-builtin-display` preference is on; every other
    /// output keeps it. Resolving it here keeps the applied frames, the
    /// overflow decisions and the ratio recommendation on one path.
    pub fn output_options(&self, output: OutputId) -> LayoutOptions {
        let mut options = self.output_layout(output).unwrap_or_default().options;
        let is_builtin = self.output(output).is_some_and(|o| o.builtin);
        options.margins = self.policy.screen_padding.on_output(is_builtin);
        options
    }

    /// Picks the built-in layout of `output`, honoring the current arrangement mode.
    pub fn set_output_layout(&mut self, output: OutputId, layout: LayoutId) {
        let scope = self.slot_scope(Some(output));
        self.ensure_slot(&scope).pick(layout);
    }

    /// Stores options for `output`, honoring the current arrangement mode.
    pub fn set_output_options(&mut self, output: OutputId, options: LayoutOptions) {
        let scope = self.slot_scope(Some(output));
        self.ensure_slot(&scope).options = options;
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
