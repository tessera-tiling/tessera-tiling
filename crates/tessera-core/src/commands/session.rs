// SPDX-License-Identifier: GPL-3.0-or-later
//! Session-wide commands: scope, arrangement, workspace, tiling and toggles.

use super::*;

pub(super) fn select_scope(
    state: &mut Session,
    scope: TilingScope,
) -> Result<Vec<Effect>, CoreError> {
    if let TilingScope::Output(output) = scope
        && !state.work_areas().contains_key(&output)
    {
        return Err(CoreError::UnknownOutput(output));
    }
    if scope == state.policy.scope {
        return Ok(Vec::new());
    }

    let previous = state.tiled_outputs();
    state.update_policy(|policy| policy.scope = scope);
    let current = state.tiled_outputs();

    let mut effects = Vec::new();
    for output in previous.iter().filter(|output| !current.contains(output)) {
        effects.push(Effect::LeaveUntouched { output: *output });
    }
    effects.extend(frame_effects(state, &current)?);
    Ok(effects)
}

pub(super) fn select_arrangement(
    state: &mut Session,
    mode: ArrangementMode,
) -> Result<Vec<Effect>, CoreError> {
    if mode == state.policy.arrangement {
        return Ok(Vec::new());
    }

    state.update_policy(|policy| policy.arrangement = mode);
    if mode == ArrangementMode::IndependentPerOutput {
        // Seed every output that has no independent entry with the current
        // shared layout. Existing entries persist across Shared → Independent
        // → Shared round-trips; switching back to Shared does not copy an
        // output's layout/options into the shared slot.
        let outputs: Vec<OutputId> = state.work_areas().keys().copied().collect();
        for output in outputs {
            let scope = state.slot_scope(Some(output));
            state.slot_mut(scope.slot.output);
        }
    }

    let targets = state.tiled_outputs();
    frame_effects(state, &targets)
}

pub(super) fn select_workspace(
    state: &mut Session,
    workspace: WorkspaceId,
) -> Result<Vec<Effect>, CoreError> {
    if workspace == state.workspace && state.intent.workspace.is_none() {
        if state.policy.workspace_auto_back_and_forth
            && let Some(previous) = state.previous_workspace
            && previous != state.workspace
        {
            return select_workspace(state, previous);
        }
        return Ok(Vec::new());
    }
    if workspace != state.workspace {
        state.previous_workspace = Some(state.workspace);
    }
    state.intent.workspace = (workspace != state.workspace).then_some(crate::observed::Intent {
        value: workspace,
        issued_after: state.observed_seq,
    });
    Ok(vec![Effect::ActivateWorkspace { workspace }])
}

pub(super) fn select_previous_workspace(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    let Some(previous) = state.previous_workspace else {
        return Ok(Vec::new());
    };
    if previous == state.workspace {
        return Ok(Vec::new());
    }
    select_workspace(state, previous)
}

pub(super) fn toggle_presentation_mode(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    state.presentation_mode = !state.presentation_mode;
    let mut effects = Vec::new();
    if state.presentation_mode && state.scratchpad_visible {
        state.scratchpad_visible = false;
        if let Some(scratchpad) = state.scratchpad_window
            && state.window(scratchpad).is_some()
        {
            effects.push(Effect::MinimizeWindow { window: scratchpad });
        }
    }
    effects.extend(frame_effects(state, &state.tiled_outputs())?);
    Ok(effects)
}

pub(super) fn toggle_focus_follows_mouse(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    let enabled = !state.policy.focus_follows_mouse;
    state.update_policy(|policy| policy.focus_follows_mouse = enabled);
    Ok(vec![Effect::SetFocusFollowsMouse { enabled }])
}

pub(super) fn toggle_new_windows_to_main(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    let enabled = !state.policy.new_windows_to_main;
    state.update_policy(|policy| policy.new_windows_to_main = enabled);
    Ok(vec![Effect::SetNewWindowsToMain { enabled }])
}

/// The HUD request, when the user enabled that HUD.
pub(super) fn hud_request(enabled: bool, effect: Effect) -> Vec<Effect> {
    enabled.then_some(effect).into_iter().collect()
}

/// Turns tiling on (`Some(true)`), off (`Some(false)`), or flips it (`None`).
pub(super) fn set_tiling(
    state: &mut Session,
    enabled: Option<bool>,
) -> Result<Vec<Effect>, CoreError> {
    let enabled = enabled.unwrap_or(!state.policy.tiling_enabled);
    state.update_policy(|policy| policy.tiling_enabled = enabled);
    let mut effects = vec![Effect::SetTilingEnabled { enabled }];
    if enabled {
        for output in state.tiled_outputs() {
            effects.extend(
                windows_to_minimize_for_output(state, output)
                    .into_iter()
                    .map(|window| Effect::MinimizeWindow { window }),
            );
            effects.push(Effect::Retile { output });
        }
    }
    Ok(effects)
}

/// Raises or lowers `window-max-count` by one, saturating at both ends.
pub(super) fn change_window_max_count(
    state: &mut Session,
    increase: bool,
) -> Result<Vec<Effect>, CoreError> {
    let count = state.policy.window_max_count;
    let count = if increase {
        count.saturating_add(1)
    } else {
        count.saturating_sub(1)
    };
    state.update_policy(|policy| policy.window_max_count = count);
    frame_effects(state, &state.tiled_outputs())
}
