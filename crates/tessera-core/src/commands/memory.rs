// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout memory and presets: what a workspace remembers and the named presets.

use super::transfer::check_workspace;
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
            .values()
            .flat_map(|area| area.remembered_layouts.iter().cloned())
            .filter(|entry| entry.workspace == state.live_workspace(entry.output))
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
                        slot.workspace == Some(state.live_workspace(slot.output))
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
                Some(state.live_workspace(output))
            },
            output,
        };
        state.layouts.insert(target, s);
    }
    Ok(Vec::new())
}

/// Creates the missing slot of each of `outputs` on `workspace`, with the layout the
/// workspace shares, so an output does not take the layout of the workspace it is left from.
fn ensure_output_slots(
    state: &mut Session,
    workspace: Option<WorkspaceId>,
    outputs: impl IntoIterator<Item = OutputId>,
) {
    let shared = crate::model::LayoutSlot {
        workspace,
        output: None,
    };
    let base = state.layouts.get(&shared).cloned().unwrap_or_else(|| {
        let shown = state.effective(None);
        crate::model::SlotLayout::new(shown.layout(), None, shown.options)
    });
    for output in outputs {
        let slot = crate::model::LayoutSlot {
            workspace,
            output: Some(output),
        };
        state.layouts.entry(slot).or_insert_with(|| base.clone());
    }
}

/// The first monitor refusing a workspace pick, including monitors that
/// currently show a different workspace from the focused one.
#[must_use]
pub fn workspace_layout_refusal(
    state: &Session,
    workspace: WorkspaceId,
    layout: LayoutId,
) -> Option<(OutputId, CoreError)> {
    let mut candidate = state.clone();
    let mut effects = set_workspace_layout(&mut candidate, workspace, layout).ok()?;
    refused_retile(state, &candidate, &mut effects)
}

pub(super) fn refused_retile(
    before: &Session,
    after: &Session,
    effects: &mut [Effect],
) -> Option<(OutputId, CoreError)> {
    for effect in effects {
        if let Effect::Retile { output } = *effect {
            match retile_after_change(before, after, output) {
                Ok(next) => *effect = next,
                Err(error) => return Some((output, error)),
            }
        }
    }
    None
}

/// Sets a workspace's layout: the shared one and, with a layout per output, the one of each
/// of its outputs. Their main pane options stay. In the shared arrangement the layouts of the
/// outputs are not shown, and are kept for when each output has its own again. So is the one of
/// an output that shows another workspace now.
pub(super) fn set_workspace_layout(
    state: &mut Session,
    workspace: WorkspaceId,
    layout: LayoutId,
) -> Result<Vec<Effect>, CoreError> {
    check_workspace(state, workspace)?;
    // Under `Global` no workspace has a layout of its own: the choice
    // for the current one sets the one layout on screen, and a choice
    // for another one has nothing to set.
    let remembered = state.policy.layout_memory == LayoutMemory::PerWorkspace;
    let independent = state.policy.arrangement == ArrangementMode::IndependentPerOutput;
    if independent && (remembered || workspace == state.workspace) {
        let owner = remembered.then_some(workspace);
        let elsewhere: Vec<OutputId> = state
            .outputs_on_every_workspace
            .iter()
            .copied()
            .filter(|output| remembered && state.area_key(workspace, *output).0 != workspace)
            .collect();
        let mut reached: Vec<OutputId> = state.work_areas().keys().copied().collect();
        reached.retain(|output| !elsewhere.contains(output));
        ensure_output_slots(state, owner, reached);
        for (slot, entry) in &mut state.layouts {
            if slot.workspace == owner
                && slot
                    .output
                    .is_some_and(|output| !elsewhere.contains(&output))
            {
                entry.pick(layout);
            }
        }
    }
    if workspace == state.workspace {
        let scope = state.slot_scope(None);
        state.slot_mut(scope.slot.output).pick(layout);
        for output in state.tiled_outputs() {
            state.uncover(Some(output));
        }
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
        };
        let entry = state.layouts.entry(scope.slot).or_default();
        entry.pick(layout);
        Ok(retile_showing(state, workspace))
    } else {
        Ok(Vec::new())
    }
}

/// A connected monitor in a shared arrangement has no independent layout to edit.
fn check_monitor_slot(state: &Session, output: Option<OutputId>) -> Result<(), CoreError> {
    if let Some(output) = output
        && state.policy.arrangement == ArrangementMode::Shared
    {
        return Err(if state.output(output).is_some() {
            CoreError::Unhandled
        } else {
            CoreError::UnknownOutput(output)
        });
    }
    Ok(())
}

/// Sets the layout one monitor shows for a workspace.
pub(super) fn set_workspace_output_layout(
    state: &mut Session,
    workspace: WorkspaceId,
    output: OutputId,
    layout: LayoutId,
) -> Result<Vec<Effect>, CoreError> {
    check_workspace(state, workspace)?;
    check_monitor_slot(state, Some(output))?;
    if [state.workspace, state.live_workspace(Some(output))].contains(&workspace)
        || state.policy.layout_memory == LayoutMemory::Global
    {
        state.slot_mut(Some(output)).pick(layout);
        require_room(state, output)?;
        return Ok(vec![Effect::Retile { output }]);
    }
    let outputs: Vec<OutputId> = state.work_areas().keys().copied().collect();
    ensure_output_slots(state, Some(workspace), outputs);
    let slot = crate::model::LayoutSlot {
        workspace: Some(workspace),
        output: Some(output),
    };
    if let Some(entry) = state.layouts.get_mut(&slot) {
        entry.pick(layout);
    }
    Ok(Vec::new())
}

/// Puts back the options of one slot, keeping its layout and choice. The caller
/// that projected them recomputes what is on screen.
pub(super) fn restore_slot_options(
    state: &mut Session,
    slot: crate::model::LayoutSlot,
    options: LayoutOptions,
) -> Result<Vec<Effect>, CoreError> {
    check_monitor_slot(state, slot.output)?;
    state.layouts.entry(slot).or_default().user_mut().options = options;
    Ok(Vec::new())
}

/// Puts back a whole slot entry; only a slot on screen retiles.
pub(super) fn restore_slot(
    state: &mut Session,
    slot: crate::model::LayoutSlot,
    entry: crate::model::SlotLayout,
) -> Result<Vec<Effect>, CoreError> {
    check_monitor_slot(state, slot.output)?;
    if state.layouts.get(&slot) == Some(&entry) {
        return Ok(Vec::new());
    }
    state.layouts.insert(slot, entry);
    Ok(match slot.workspace {
        Some(workspace) if workspace != state.workspace => retile_showing(state, workspace),
        _ => retile_tiled(state),
    })
}

/// Retiles the outputs that show `workspace`: none for one that is not active, except an output
/// that shows the same windows on every workspace.
fn retile_showing(state: &Session, workspace: WorkspaceId) -> Vec<Effect> {
    let mut effects = retile_tiled(state);
    effects.retain(|effect| {
        matches!(effect, Effect::Retile { output }
            if state.layout_slot(Some(*output)).workspace == Some(workspace))
    });
    effects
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
        let output = self.command_output();
        let slot_layout = self.effective(output);
        let area = output.and_then(|out| self.areas.get(&self.area_key(self.workspace, out)));
        let bsp_splits = area
            .and_then(|a| a.bsp.as_ref())
            .map(crate::layout::bsp::BspTree::split_ratios)
            .unwrap_or_default();
        let weights = area
            .and_then(|a| a.weights.get(&slot_layout.layout()).cloned())
            .unwrap_or_default();
        crate::model::LayoutPreset {
            layout: slot_layout.layout(),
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
    let monitor = CommandTarget::resolve(state, None)?;
    if let Some(effects) = monitor.excluded(state) {
        return Ok(effects);
    }
    let target = switch_layout(state, preset.layout, monitor.output)?;
    let outputs = match &target {
        Target::Unchanged => Vec::new(),
        Target::InScope(outputs) => outputs.clone(),
    };
    let ratio = clamp_main_ratio(preset.main_pane_ratio);
    let count = preset.main_pane_count.max(1);
    let _ = mutate_options(state, monitor.output, |options| {
        options.main_pane_ratio = ratio;
        options.main_pane_count = count;
        Ok(())
    })?;
    for output in &outputs {
        let area = state
            .areas
            .entry(state.area_key(state.workspace, *output))
            .or_default();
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
    Ok(Vec::new())
}
