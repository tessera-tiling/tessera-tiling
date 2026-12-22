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
    Ok(state.scope_layout(&scope).layout)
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
    if let Some(output) = excluded_target(state, target)? {
        return Ok(Target::OutOfScope(output));
    }

    let scope = state.resolve_scope(target)?;
    let slot = scope.slot.output;
    let current = state.scope_layout(&scope).layout;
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
    if let Some(output) = excluded_target(state, target)? {
        return Ok(Target::OutOfScope(output));
    }

    let scope = state.resolve_scope(target)?;
    let output = scope.slot.output;
    let previous = state.scope_layout(&scope);
    state.remember_layout(RememberedLayout {
        workspace: state.workspace,
        output,
        layout: previous.layout,
        options: previous.options,
    });
    let restored = state.remembered_options(state.workspace, output, layout);
    let options = restored.unwrap_or(LayoutOptions {
        main_pane_ratio: LayoutOptions::default().main_pane_ratio,
        ..previous.options
    });
    let entry = state.ensure_slot(&scope);
    entry.options = options;
    entry.layout = layout;
    entry.choice = crate::model::LayoutChoice::Native;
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
    let crowded = crowded_output(state, on);
    let target = mutate_options(state, on, mutate)?;
    size_effects(state, target, on, crowded)
}

pub(super) fn resize_main(
    state: &mut Session,
    expand: bool,
    on: Option<OutputId>,
) -> Result<Vec<Effect>, CoreError> {
    let step = state.policy.resize_step;
    if !crate::model::resize_step_in_bounds(step) {
        return Err(CoreError::InvalidResizeStep);
    }
    let mut effects = option_effects(state, on, |options| {
        options.main_pane_ratio = (options.main_pane_ratio + if expand { step } else { -step })
            .clamp(MIN_MAIN_RATIO, MAX_MAIN_RATIO);
        Ok(())
    })?;
    delegate_to_custom_layout(
        state,
        &mut effects,
        if expand {
            MainPaneCommand::ExpandMain
        } else {
            MainPaneCommand::ShrinkMain
        }
        .into(),
        on,
    )?;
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
) -> Result<Vec<Effect>, CoreError> {
    let mut effects = option_effects(state, None, |options| {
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
        &mut effects,
        if increase {
            MainPaneCommand::IncreaseMain
        } else {
            MainPaneCommand::DecreaseMain
        }
        .into(),
        None,
    )?;
    Ok(effects)
}

/// Appends the custom-layout delegation to a native command's effects.
///
/// A command that left an out-of-scope output alone did not write anything, so
/// it has nothing to delegate either.
fn delegate_to_custom_layout(
    state: &Session,
    effects: &mut Vec<Effect>,
    command: ForwardedCommand,
    on: Option<OutputId>,
) -> Result<(), CoreError> {
    if effects
        .iter()
        .any(|effect| matches!(effect, Effect::LeaveUntouched { .. }))
    {
        return Ok(());
    }
    if let Some(effect) = custom_layout_forward(state, command, on)? {
        effects.push(effect);
    }
    Ok(())
}

/// Applies `mutate` to the option set of every output the command affects.
///
/// In shared mode the single option set is mutated once and every in-scope
/// output is retiled; in independent mode only the focused output's options
/// change, acting on the focused screen. A command that names its output acts on that
/// one, wherever the focus is. An output outside the scope gets nothing in either mode.
pub(super) fn mutate_options<F>(
    state: &mut Session,
    on: Option<OutputId>,
    mutate: F,
) -> Result<Target, CoreError>
where
    F: FnOnce(&mut LayoutOptions) -> Result<(), CoreError>,
{
    if let Some(output) = excluded_target(state, on)? {
        return Ok(Target::OutOfScope(output));
    }

    let scope = state.resolve_scope(on)?;
    let mut options = state.scope_layout(&scope).options;
    mutate(&mut options)?;
    state.ensure_slot(&scope).options = options;
    Ok(Target::InScope(match scope.slot.output {
        None => state.tiled_outputs(),
        Some(output) => vec![output],
    }))
}

pub(super) fn custom_layout_command(
    state: &mut Session,
    command: CustomCommand,
) -> Result<Vec<Effect>, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(vec![Effect::LeaveUntouched { output }]);
    }
    let output = state.focused_output().ok_or(CoreError::NoActiveWindow)?;
    Ok(vec![Effect::ForwardToCustomLayout {
        command: command.into(),
        output,
        workspace: state.workspace,
    }])
}

/// The `ForwardToCustomLayout` effect for `command`, when a layout owner is
/// resolvable.
///
/// Native main-pane commands also exist in the reference implementation's
/// custom layouts (as the `commands` keys `expandMain`, `shrinkMain`,
/// `increaseMain`, and `decreaseMain`), so the reducer always offers the
/// delegation. The protocol-neutral core does not track whether a JavaScript
/// layout currently owns the arrangement: the adapter ignores the effect when
/// no custom layout is active, exactly as it does for `command1`–`command4`.
///
/// An output outside the scope or a state without any resolvable output returns
/// `None`; the native command already produced its own effects and nothing is
/// delegated.
pub(super) fn custom_layout_forward(
    state: &Session,
    command: ForwardedCommand,
    on: Option<OutputId>,
) -> Result<Option<Effect>, CoreError> {
    if excluded_target(state, on)?.is_some() {
        return Ok(None);
    }
    let Some(output) = on.or_else(|| state.focused_output()) else {
        return Ok(None);
    };
    Ok(Some(Effect::ForwardToCustomLayout {
        command,
        output,
        workspace: state.workspace,
    }))
}

/// Resets main pane ratio, weights, and BSP split ratios to equal defaults.
pub(super) fn equalize_splits(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(vec![Effect::LeaveUntouched { output }]);
    }
    let crowded = crowded_output(state, None);
    let default_ratio = LayoutOptions::default().main_pane_ratio;
    let target = mutate_options(state, None, |options| {
        options.main_pane_ratio = default_ratio;
        Ok(())
    })?;
    let outputs = match &target {
        Target::OutOfScope(output) => return Ok(vec![Effect::LeaveUntouched { output: *output }]),
        Target::Unchanged => Vec::new(),
        Target::InScope(outputs) => outputs.clone(),
    };
    for output in &outputs {
        if let Some(area) = state.areas.get_mut(&(state.workspace, *output)) {
            area.weights.clear();
            if let Some(tree) = area.bsp.as_mut() {
                tree.equalize();
            }
        }
    }
    size_effects(state, Target::InScope(outputs), None, crowded)
}

/// Flips the orientation of the BSP split above the focused window.
pub(super) fn flip_bsp_split(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(vec![Effect::LeaveUntouched { output }]);
    }
    let window = active_window(state)?;
    let output = state
        .window(window)
        .map(crate::observed::Window::output)
        .ok_or(CoreError::UnknownWindow(window))?;
    let Some(tree) = state
        .areas
        .get_mut(&(state.workspace, output))
        .and_then(|area| area.bsp.as_mut())
    else {
        return Ok(Vec::new());
    };
    let Some(&split_index) = tree.splits_above(window).first() else {
        return Ok(Vec::new());
    };
    if !tree.flip_split(split_index) {
        return Ok(Vec::new());
    }
    frame_effects(state, &[output])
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
