// SPDX-License-Identifier: GPL-3.0-or-later
//! Commands that register, remove, focus, float and pin windows.

use super::*;
use crate::layout::LayoutError;

pub(super) fn add_window(
    state: &mut Session,
    window: crate::observed::Window,
) -> Result<Vec<Effect>, CoreError> {
    if state.window(window.id()).is_some() {
        return Ok(vec![Effect::Noop]);
    }
    let output = window.output();
    let window_id = window.id();
    let window_workspace = window.observed.membership.workspace_or(state.workspace);
    // A sticky window is on every workspace, so it is eligible on the active one.
    let eligible = state
        .effective_membership(&window)
        .contains(state.workspace);
    let participates = state.window_placement(&window).is_tiled();
    let mut rank = state.area_members(window_workspace, output);
    rank.retain(|id| *id != window_id);
    if state.policy.new_windows_to_main {
        if eligible
            && participates
            && let Some(main) = state.tiled_window_ids(output).first()
        {
            state
                .areas
                .entry((window_workspace, output))
                .or_default()
                .previous_main = Some(*main);
        }
        rank.insert(0, window_id);
    } else {
        rank.push(window_id);
    }
    state
        .areas
        .entry((window_workspace, output))
        .or_default()
        .rank = rank;
    state.windows.insert(window_id, window);
    if eligible && participates {
        state
            .areas
            .entry((window_workspace, output))
            .or_default()
            .bsp
            .get_or_insert_with(Default::default)
            .insert(window_id);
    }
    if eligible && state.scope_contains(output) {
        frame_effects(state, &[output])
    } else {
        Ok(vec![Effect::Noop])
    }
}

pub(super) fn remove_window(
    state: &mut Session,
    window: WindowId,
) -> Result<Vec<Effect>, CoreError> {
    let removed = state
        .windows
        .remove(&window)
        .ok_or(CoreError::UnknownWindow(window))?;
    state.prune_mru(window);
    if state.zoomed_window == Some(window) {
        state.zoomed_window = None;
    }
    if state.scratchpad_window == Some(window) {
        state.scratchpad_window = None;
        state.scratchpad_visible = false;
    }
    for area in state.areas.values_mut() {
        area.rank.retain(|id| *id != window);
        if let Some(tree) = area.bsp.as_mut() {
            tree.remove(window);
        }
        if area.focus_history.current == Some(window) {
            area.focus_history.current = None;
        }
        if area.focus_history.previous == Some(window) {
            area.focus_history.previous = None;
        }
        if area.previous_main == Some(window) {
            area.previous_main = None;
        }
    }
    let output = removed.output();
    if state.active_window == Some(window) {
        state.focus_choice = Some(output);
        state.clear_active_window();
    }
    if removed.observed.membership.contains(state.workspace) && state.scope_contains(output) {
        frame_effects(state, &[output])
    } else {
        Ok(vec![Effect::Noop])
    }
}

pub(super) fn set_active_window(
    state: &mut Session,
    window: Option<WindowId>,
) -> Result<Vec<Effect>, CoreError> {
    if let Some(window) = window
        && state.window(window).is_none()
    {
        return Err(CoreError::UnknownWindow(window));
    }
    if state.active_window == window && (window.is_some() || state.focus_choice.is_none()) {
        return Ok(vec![Effect::Noop]);
    }
    let unzoomed_output = if state.zoomed_window.is_some() && state.zoomed_window != window {
        let out = state
            .zoomed_window
            .and_then(|z| state.window(z))
            .map(|w| w.output());
        state.zoomed_window = None;
        out
    } else {
        None
    };
    state.request_focus(window)?;
    if window.is_none() {
        state.focus_choice = None;
    }
    let mut effects = Vec::new();
    if let Some(output) = unzoomed_output
        && let Ok(placements) = state.placements_for_output(output)
    {
        effects.push(Effect::ApplyFrames { output, placements });
    }
    if let Some(window) = window {
        effects.push(Effect::FocusWindow { window });
    } else if effects.is_empty() {
        effects.push(Effect::Noop);
    }
    Ok(effects)
}

pub(super) fn focus_window(
    state: &mut Session,
    window: WindowId,
) -> Result<Vec<Effect>, CoreError> {
    if state.window(window).is_none() {
        return Err(CoreError::UnknownWindow(window));
    }
    state.request_focus(Some(window))?;
    Ok(vec![Effect::FocusWindow { window }])
}

pub(super) fn toggle_float(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    let window = active_window(state)?;
    let floating = state
        .window(window)
        .map(crate::observed::Window::is_floating)
        .ok_or(CoreError::UnknownWindow(window))?;
    set_window_floating(state, window, !floating)
}

pub(super) fn set_window_floating(
    state: &mut Session,
    window: WindowId,
    floating: bool,
) -> Result<Vec<Effect>, CoreError> {
    let snapshot = state
        .window(window)
        .ok_or(CoreError::UnknownWindow(window))?;
    let output = snapshot.output();
    let current = snapshot.is_floating();
    if let Some(effects) = leave_if_excluded(state, output) {
        return Ok(effects);
    }
    if current == floating {
        if floating && snapshot.model.overflow_float().is_some() {
            let window = state
                .window_mut(window)
                .ok_or(CoreError::UnknownWindow(window))?;
            window.model.set_user_float(true);
        }
        return Ok(vec![Effect::Noop]);
    }
    state
        .window_mut(window)
        .ok_or(CoreError::UnknownWindow(window))?
        .model
        .set_user_float(floating);
    match frame_effects(state, &[output]) {
        // The others may still not fit, which is no reason to hold back the float.
        Err(CoreError::Layout(LayoutError::FloorsExceedArea)) if floating => {
            Ok(vec![Effect::Retile { output }])
        }
        effects => effects,
    }
}

pub(super) fn toggle_sticky(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    let window = active_window(state)?;
    let sticky = state
        .window(window)
        .map(|snapshot| state.effective_membership(snapshot).is_sticky())
        .ok_or(CoreError::UnknownWindow(window))?;
    set_window_sticky(state, window, !sticky)
}

pub(super) fn set_window_sticky(
    state: &mut Session,
    window: WindowId,
    sticky: bool,
) -> Result<Vec<Effect>, CoreError> {
    let seq = state.observed_seq;
    let target = if sticky {
        crate::observed::WindowMembership::All
    } else {
        crate::observed::WindowMembership::One(state.workspace)
    };
    let snapshot = state
        .window(window)
        .ok_or(CoreError::UnknownWindow(window))?;
    let output = snapshot.output();
    let current = state.effective_membership(snapshot);
    // Same scope contract as floating: an excluded output is left untouched.
    if let Some(effects) = leave_if_excluded(state, output) {
        return Ok(effects);
    }
    if current == target {
        return Ok(vec![Effect::Noop]);
    }
    let snapshot = state
        .window_mut(window)
        .ok_or(CoreError::UnknownWindow(window))?;
    snapshot.intent.membership = Some(crate::observed::Intent {
        value: target,
        issued_after: seq,
    });
    Ok(vec![Effect::SetWindowSticky { window, sticky }])
}
