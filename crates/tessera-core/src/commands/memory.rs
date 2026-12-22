// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout memory and presets: what a workspace remembers and the named presets.

use super::transfer::{check_workspace, workspace_count};
use super::*;

/// Chooses whether a workspace switch swaps the layouts.
pub(super) fn set_layout_memory(
    state: &mut Session,
    memory: LayoutMemory,
) -> Result<Vec<Effect>, CoreError> {
    let was_per_workspace = state.policy.layout_memory == LayoutMemory::PerWorkspace;
    let entering_global = memory == LayoutMemory::Global && was_per_workspace;
    let entering_per_workspace = memory == LayoutMemory::PerWorkspace && !was_per_workspace;
    // The current workspace's layout and per-layout options travel into the
    // global slot; other workspaces' stay in `Area` / `layouts` for when the
    // memory turns per workspace again.
    let carried: Vec<_> = if entering_global {
        state
            .areas
            .iter()
            .filter(|((ws, _), _)| *ws == state.workspace)
            .flat_map(|(_, area)| area.remembered_layouts.iter().cloned())
            .collect()
    } else {
        Vec::new()
    };
    let active_slots: Vec<(Option<OutputId>, crate::model::SlotLayout)> =
        if entering_global || entering_per_workspace {
            state
                .layouts
                .iter()
                .filter(|(slot, _)| {
                    if entering_global {
                        slot.workspace == Some(state.workspace)
                    } else {
                        slot.workspace.is_none()
                    }
                })
                .map(|(slot, s)| (slot.output, s.clone()))
                .collect()
        } else {
            Vec::new()
        };
    state.update_policy(|policy| policy.layout_memory = memory);
    for entry in carried {
        state.remember_layout(entry);
    }
    for (output, s) in active_slots {
        let target = crate::model::LayoutSlot {
            workspace: if entering_global {
                None
            } else {
                Some(state.workspace)
            },
            output,
        };
        state.layouts.insert(target, s);
    }
    Ok(vec![Effect::Noop])
}

/// Creates the missing slot of every connected output on `workspace`, with the layout the
/// workspace shares, so an output does not take the layout of the workspace it is left from.
fn ensure_output_slots(state: &mut Session, workspace: Option<WorkspaceId>) {
    let shared = crate::model::LayoutSlot {
        workspace,
        output: None,
    };
    let base = state.layouts.get(&shared).cloned().unwrap_or_else(|| {
        let shown = state.shared_layout();
        crate::model::SlotLayout {
            layout: shown.layout,
            choice: crate::model::LayoutChoice::Native,
            options: shown.options,
        }
    });
    let outputs: Vec<OutputId> = state.work_areas().keys().copied().collect();
    for output in outputs {
        let slot = crate::model::LayoutSlot {
            workspace,
            output: Some(output),
        };
        state.layouts.entry(slot).or_insert_with(|| base.clone());
    }
}

/// Sets a workspace's layout: the shared one and, with a layout per output, the one of each
/// of its outputs. Their main pane options stay. In the shared arrangement the layouts of the
/// outputs are not shown, and are kept for when each output has its own again.
pub(super) fn set_workspace_layout(
    state: &mut Session,
    workspace: WorkspaceId,
    layout: LayoutId,
) -> Result<Vec<Effect>, CoreError> {
    check_workspace(workspace_count(state)?, workspace.raw())?;
    // Under `Global` no workspace has a layout of its own: the choice
    // for the current one sets the one layout on screen, and a choice
    // for another one has nothing to set.
    let remembered = state.policy.layout_memory == LayoutMemory::PerWorkspace;
    let independent = state.policy.arrangement == ArrangementMode::IndependentPerOutput;
    if independent && (remembered || workspace == state.workspace) {
        let owner = remembered.then_some(workspace);
        ensure_output_slots(state, owner);
        for (slot, entry) in &mut state.layouts {
            if slot.workspace == owner && slot.output.is_some() {
                entry.layout = layout;
                entry.choice = crate::model::LayoutChoice::Native;
            }
        }
    }
    if workspace == state.workspace {
        let scope = state.slot_scope(None);
        state.ensure_slot(&scope).layout = layout;
        Ok(state
            .tiled_outputs()
            .into_iter()
            .map(|output| Effect::Retile { output })
            .collect())
    } else if remembered {
        let scope = crate::model::ResolvedScope {
            slot: crate::model::LayoutSlot {
                workspace: Some(workspace),
                output: None,
            },
            reach: crate::model::ScopeReach::ThisSlot,
        };
        let entry = state.ensure_slot(&scope);
        entry.layout = layout;
        Ok(Vec::new())
    } else {
        Ok(Vec::new())
    }
}

/// Sets the layout one monitor shows for a workspace.
pub(super) fn set_workspace_output_layout(
    state: &mut Session,
    workspace: WorkspaceId,
    output: OutputId,
    layout: LayoutId,
) -> Result<Vec<Effect>, CoreError> {
    check_workspace(workspace_count(state)?, workspace.raw())?;
    let remembered = state.policy.layout_memory == LayoutMemory::PerWorkspace;
    if workspace == state.workspace || !remembered {
        select_arrangement(state, ArrangementMode::IndependentPerOutput)?;
        let options = state.shared_layout().options;
        let slot = state.layout_slot(Some(output));
        state
            .layouts
            .entry(slot)
            .or_insert_with(|| crate::model::SlotLayout {
                layout,
                choice: crate::model::LayoutChoice::Native,
                options,
            })
            .layout = layout;
        return Ok(vec![Effect::Retile { output }]);
    }
    let effects = select_arrangement(state, ArrangementMode::IndependentPerOutput)?;
    ensure_output_slots(state, Some(workspace));
    let slot = crate::model::LayoutSlot {
        workspace: Some(workspace),
        output: Some(output),
    };
    if let Some(entry) = state.layouts.get_mut(&slot) {
        entry.layout = layout;
        entry.choice = crate::model::LayoutChoice::Native;
    }
    Ok(effects)
}

/// Puts back the options of one slot, keeping its layout and choice. The caller
/// that projected them recomputes what is on screen.
pub(super) fn restore_slot_options(
    state: &mut Session,
    slot: crate::model::LayoutSlot,
    options: LayoutOptions,
) -> Result<Vec<Effect>, CoreError> {
    state.layouts.entry(slot).or_default().options = options;
    Ok(Vec::new())
}

/// Puts back a whole slot entry; only a slot on screen retiles.
pub(super) fn restore_slot(
    state: &mut Session,
    slot: crate::model::LayoutSlot,
    entry: crate::model::SlotLayout,
) -> Result<Vec<Effect>, CoreError> {
    if state.layouts.get(&slot) == Some(&entry) {
        return Ok(Vec::new());
    }
    state.layouts.insert(slot, entry);
    // A slot of another workspace shows nothing until that workspace is selected.
    if slot
        .workspace
        .is_some_and(|workspace| workspace != state.workspace)
    {
        return Ok(Vec::new());
    }
    Ok(retile_tiled(state))
}

fn retile_tiled(state: &Session) -> Vec<Effect> {
    state
        .tiled_outputs()
        .into_iter()
        .map(|output| Effect::Retile { output })
        .collect()
}

impl Session {
    /// The active layout, its options, BSP splits and weights, as a preset to save.
    #[must_use]
    pub fn layout_preset(&self) -> crate::model::LayoutPreset {
        let scope = self.resolve_scope(None).ok();
        let output = scope
            .and_then(|scope| scope.slot.output)
            .or_else(|| self.focused_output());
        let slot_layout = self.command_layout();
        let area = output.and_then(|out| self.areas.get(&(self.workspace, out)));
        let bsp_splits = area
            .and_then(|a| a.bsp.as_ref())
            .map(crate::layout::bsp::BspTree::split_ratios)
            .unwrap_or_default();
        let weights = area
            .and_then(|a| a.weights.get(&slot_layout.layout).cloned())
            .unwrap_or_default();
        crate::model::LayoutPreset {
            layout: slot_layout.layout,
            main_pane_ratio: slot_layout.options.main_pane_ratio,
            main_pane_count: slot_layout.options.main_pane_count,
            bsp_splits,
            weights,
        }
    }
}

/// Applies `preset` to the active workspace/output.
pub(super) fn apply_preset(
    state: &mut Session,
    preset: &crate::model::LayoutPreset,
) -> Result<Vec<Effect>, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(vec![Effect::LeaveUntouched { output }]);
    }
    let target = switch_layout(state, preset.layout, None)?;
    let outputs = match &target {
        Target::OutOfScope(output) => return Ok(vec![Effect::LeaveUntouched { output: *output }]),
        Target::Unchanged => Vec::new(),
        Target::InScope(outputs) => outputs.clone(),
    };
    let ratio = clamp_main_ratio(preset.main_pane_ratio);
    let count = preset.main_pane_count.max(1);
    let _ = mutate_options(state, None, |options| {
        options.main_pane_ratio = ratio;
        options.main_pane_count = count;
        Ok(())
    })?;
    for output in &outputs {
        let area = state.areas.entry((state.workspace, *output)).or_default();
        if !preset.weights.is_empty() {
            area.weights.insert(preset.layout, preset.weights.clone());
        }
        if !preset.bsp_splits.is_empty() {
            let tree = area
                .bsp
                .get_or_insert_with(crate::layout::bsp::BspTree::new);
            tree.remember(&preset.bsp_splits);
        }
    }
    target_effects(state, Target::InScope(outputs), None, true)
}

/// Deletes a saved layout preset by `name`.
pub(super) fn delete_preset(state: &mut Session, name: &str) -> Result<Vec<Effect>, CoreError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidPresetName);
    }
    if !state.presets.delete(trimmed) {
        return Err(CoreError::UnknownPreset);
    }
    Ok(vec![Effect::Noop])
}
