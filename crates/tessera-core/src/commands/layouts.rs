// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout selection, layout options and the custom-layout delegation.

use super::*;
use crate::actions::{CustomCommand, MainPaneCommand};

/// The layout that a selection or cycle starts from.
pub(super) fn current_layout(
    state: &Session,
    target: Option<OutputId>,
) -> Result<LayoutId, CoreError> {
    let scope = state.resolve_scope(target)?;
    // With no target, only a single tiled monitor has an unambiguous visible layout.
    let shown = scope
        .slot
        .output
        .or(target)
        .or_else(|| match state.tiled_outputs().as_slice() {
            [only] => Some(*only),
            _ => None,
        });
    Ok(state.effective(shown).layout())
}

/// `select-<layout>-layout` shortcut: selects `requested`, or toggles back
/// when it is current.
///
/// Layout selection resolves `currentLayoutKey == layoutString ? previousLayoutKey:
/// layoutString` and records the layout it left. Without a
/// previous layout the request does nothing.
pub(super) fn toggle_layout(
    state: &mut Session,
    requested: LayoutId,
    target: Option<OutputId>,
) -> Result<Target, CoreError> {
    let scope = state.resolve_scope(target)?;
    let slot = scope.slot.output;
    let current = current_layout(state, target)?;
    let layout = if current == requested {
        match state.previous_layouts.get(slot) {
            Some(previous) => previous,
            None => return Ok(Target::Unchanged),
        }
    } else {
        requested
    };
    state.previous_layouts.insert(slot, current);
    switch_layout(state, layout, target)
}

/// Writes a layout into the shared slot or into the focused output's slot.
///
/// Each layout owns its `main_pane_ratio`: switching away remembers the
/// leaving layout's options and switching to a layout restores its own, as in
/// upstream where every `Layout` instance in `ScreenManager.layouts` keeps a
/// private `mainPaneRatio` across selections. A
/// layout never visited on this slot starts at the upstream default of `0.5`,
/// not at the ratio the previous layout left behind. The default was checked
/// at the pinned commit in every ratio-bearing layout (`TallLayout`,
/// `TallRightLayout`, `WideLayout`, `TwoPaneLayout`, `ThreeColumnLayout`,
/// `FourColumnLayout`, `ColumnLayout`, `RowLayout`, `WidescreenTallLayout`):
/// all declare `mainPaneRatio: CGFloat = 0.5`. The audit's claim of `0.62`
/// for `Tall` has no source there; `0.62` only appears as the result of one
/// `0.12` resize step in a test. Upstream's own per-layout memory is per
/// screen *and* space, matching the (workspace, output, layout) key used by
/// `Session::remember_layout`. Under `LayoutMemory::Global` the key drops
/// the workspace, so a layout keeps its options on every workspace.
pub(super) fn switch_layout(
    state: &mut Session,
    layout: LayoutId,
    target: Option<OutputId>,
) -> Result<Target, CoreError> {
    let scope = state.resolve_scope(target)?;
    let output = scope.slot.output;
    let previous = state.slot_mut(output).user().clone();
    let workspace = state.live_workspace(output);
    state.remember_layout(RememberedLayout {
        workspace,
        output,
        layout: previous.layout(),
        options: previous.options,
    });
    let restored = state.remembered_options(workspace, output, layout);
    let options = restored.unwrap_or(LayoutOptions {
        main_pane_ratio: LayoutOptions::default().main_pane_ratio,
        ..previous.options
    });
    let entry = state.slot_mut(scope.slot.output);
    entry.pick(layout);
    entry.options = options;
    state.uncover(target);
    Ok(Target::InScope(match output {
        None => state.tiled_outputs(),
        Some(output) => vec![output],
    }))
}

/// `cycle-layout`: the next configured layout on `target` that has room for its windows; the
/// last refusal when no other one has. Cycling neither toggles back nor records a previous
/// layout.
pub(super) fn cycle_layout(
    state: &mut Session,
    forward: bool,
    target: Option<OutputId>,
) -> Result<Vec<Effect>, CoreError> {
    let current = current_layout(state, target)?;
    let configured = state.configured_layouts().to_vec();
    let others = configured.iter().filter(|layout| **layout != current);
    let mut next = current;
    let mut refused = Err(CoreError::EmptyConfiguredLayouts);
    for _ in 0..others.count().max(1) {
        next = next_layout(&configured, next, forward)?;
        // A layout that is skipped leaves nothing behind, so each one runs on a copy.
        let mut tried = state.clone();
        let switched = switch_layout(&mut tried, next, target)?;
        let effects = target_effects(&mut tried, switched, target, true);
        if !matches!(&effects, Err(CoreError::Layout(error)) if error.is_refusal()) {
            *state = tried;
            return effects;
        }
        refused = effects;
    }
    refused
}

/// Next entry of the configured cycle; a layout outside the list restarts at
/// the first (forward) or last (backward) entry.
pub(super) fn next_layout(
    configured: &[LayoutId],
    current: LayoutId,
    forward: bool,
) -> Result<LayoutId, CoreError> {
    if configured.is_empty() {
        return Err(CoreError::EmptyConfiguredLayouts);
    }

    match configured.iter().position(|layout| *layout == current) {
        Some(index) => Ok(configured[wrap_step(index, configured.len(), forward)]),
        None if forward => Ok(configured[0]),
        None => Ok(configured[configured.len() - 1]),
    }
}

/// Applies an option change and turns the result into effects.
pub(super) fn option_effects<F>(
    state: &mut Session,
    on: Option<OutputId>,
    mutate: F,
) -> Result<Vec<Effect>, CoreError>
where
    F: FnOnce(&mut LayoutOptions) -> Result<(), CoreError>,
{
    rearrange(state, on, |state| mutate_options(state, on, mutate))
}

pub(super) fn resize_main(
    state: &mut Session,
    expand: bool,
    target: CommandTarget,
) -> Result<Vec<Effect>, CoreError> {
    let step = state.policy.resize_step;
    if !crate::model::resize_step_in_bounds(step) {
        return Err(CoreError::InvalidResizeStep);
    }
    let mut effects = option_effects(state, target.output, |options| {
        options.main_pane_ratio = (options.main_pane_ratio + if expand { step } else { -step })
            .clamp(MIN_MAIN_RATIO, MAX_MAIN_RATIO);
        Ok(())
    })?;
    delegate_to_custom_layout(
        state,
        target,
        &mut effects,
        if expand {
            MainPaneCommand::ExpandMain
        } else {
            MainPaneCommand::ShrinkMain
        }
        .into(),
    );
    Ok(effects)
}

/// Changes the main pane count and offers the same command to the layout
/// owner.
///
/// The forwarded names are the reference implementation's `commands` keys, so a
/// JavaScript layout that keeps its own `mainPaneCount` receives the change
/// even though the native option set is irrelevant to it.
pub(super) fn main_pane_count(
    state: &mut Session,
    increase: bool,
    target: CommandTarget,
) -> Result<Vec<Effect>, CoreError> {
    let mut effects = option_effects(state, target.output, |options| {
        if increase {
            options.main_pane_count = options.main_pane_count.saturating_add(1);
        } else {
            if options.main_pane_count <= 1 {
                return Err(CoreError::InvalidMainPaneCount);
            }
            options.main_pane_count -= 1;
        }
        Ok(())
    })?;
    delegate_to_custom_layout(
        state,
        target,
        &mut effects,
        if increase {
            MainPaneCommand::IncreaseMain
        } else {
            MainPaneCommand::DecreaseMain
        }
        .into(),
    );
    Ok(effects)
}

/// Appends the custom-layout delegation to a native command's effects.
///
/// A command that left an out-of-scope output alone did not write anything, so
/// it has nothing to delegate either.
fn delegate_to_custom_layout(
    state: &Session,
    target: CommandTarget,
    effects: &mut Vec<Effect>,
    command: ForwardedCommand,
) {
    if let Some(output) = target.output {
        effects.push(Effect::ForwardToCustomLayout {
            command,
            output,
            workspace: state.workspace,
        });
    }
}

pub(super) fn mutate_options<F>(
    state: &mut Session,
    on: Option<OutputId>,
    mutate: F,
) -> Result<Target, CoreError>
where
    F: FnOnce(&mut LayoutOptions) -> Result<(), CoreError>,
{
    let scope = state.resolve_scope(on)?;
    let output = scope
        .slot
        .output
        .or_else(|| on.filter(|_| state.cover(on).is_some()));
    let mut options = *state.options_mut(output);
    mutate(&mut options)?;
    *state.options_mut(output) = options;
    Ok(Target::InScope(match output {
        None => state.tiled_outputs(),
        Some(output) => vec![output],
    }))
}

pub(super) fn custom_layout_command(
    state: &mut Session,
    command: CustomCommand,
    target: CommandTarget,
) -> Result<Vec<Effect>, CoreError> {
    let output = target.output.ok_or(CoreError::NoActiveWindow)?;
    Ok(vec![Effect::ForwardToCustomLayout {
        command: command.into(),
        output,
        workspace: state.workspace,
    }])
}

/// Resets the main pane, line weights and BSP splits on the targeted outputs.
pub(super) fn equalize_splits(
    state: &mut Session,
    target: CommandTarget,
) -> Result<Vec<Effect>, CoreError> {
    let default_ratio = LayoutOptions::default().main_pane_ratio;
    rearrange(state, target.output, |state| {
        let target = mutate_options(state, target.output, |options| {
            options.main_pane_ratio = default_ratio;
            Ok(())
        })?;
        if let Target::InScope(outputs) = &target {
            for output in outputs {
                if let Some(area) = state
                    .areas
                    .get_mut(&state.area_key(state.workspace, *output))
                {
                    area.weights.clear();
                    if let Some(tree) = area.bsp.as_mut() {
                        tree.equalize();
                    }
                }
            }
        }
        Ok(target)
    })
}

/// Flips the orientation of the BSP split above the focused window.
pub(super) fn flip_bsp_split(
    state: &mut Session,
    target: CommandTarget,
) -> Result<Vec<Effect>, CoreError> {
    let window = active_window(state)?;
    let output = state
        .window(window)
        .map(crate::observed::Window::output)
        .ok_or(CoreError::UnknownWindow(window))?;
    if target.output != Some(output) {
        return Err(CoreError::NoActiveWindow);
    }
    rearrange(state, Some(output), |state| {
        let tree = state
            .areas
            .get_mut(&state.area_key(state.workspace, output))
            .and_then(|area| area.bsp.as_mut());
        let flipped = tree.is_some_and(|tree| {
            let split = tree.splits_above(window).first().copied();
            split.is_some_and(|split| tree.flip_split(split))
        });
        Ok(if flipped {
            Target::InScope(vec![output])
        } else {
            Target::Unchanged
        })
    })
    .map_err(|error| error.exchange(state, output, &[window]))
}

/// Sets the main pane count idempotently (must be >= 1).
pub(super) fn set_main_pane_ratio(
    state: &mut Session,
    ratio: f64,
    on: Option<OutputId>,
) -> Result<Vec<Effect>, CoreError> {
    option_effects(state, on, |options| {
        options.main_pane_ratio = clamp_main_ratio(ratio);
        Ok(())
    })
}

pub(super) fn set_main_pane_count(
    state: &mut Session,
    count: usize,
    on: Option<OutputId>,
) -> Result<Vec<Effect>, CoreError> {
    if count == 0 {
        return Err(CoreError::InvalidMainPaneCount);
    }
    option_effects(state, on, |options| {
        options.main_pane_count = count;
        Ok(())
    })
}
