// SPDX-License-Identifier: GPL-3.0-or-later
//! Screen commands: resolving a screen target and moving the focus between outputs.

use super::*;

pub(super) fn resolve_screen(state: &Session, target: ScreenTarget) -> Result<OutputId, CoreError> {
    let outputs = state.ordered_outputs();
    if outputs.is_empty() {
        return Err(CoreError::NoOutputs);
    }
    match target {
        ScreenTarget::Output(output) => {
            if state.work_areas().contains_key(&output) {
                Ok(output)
            } else {
                Err(CoreError::UnknownOutput(output))
            }
        }
        ScreenTarget::Index(index) => outputs
            .get(index as usize)
            .copied()
            .ok_or(CoreError::InvalidScreenIndex(index)),
        ScreenTarget::Next | ScreenTarget::Previous => {
            let current = state.focused_output().ok_or(CoreError::NoActiveWindow)?;
            let index = outputs
                .iter()
                .position(|output| *output == current)
                .ok_or(CoreError::UnknownOutput(current))?;
            Ok(outputs[wrap_step(index, outputs.len(), target == ScreenTarget::Next)])
        }
    }
}

pub(super) fn focus_screen(
    state: &mut Session,
    target: ScreenTarget,
) -> Result<Vec<Effect>, CoreError> {
    let output = resolve_screen(state, target)?;
    if let Some(effects) = leave_if_excluded(state, output) {
        return Ok(effects);
    }
    if state.focused_output() == Some(output) && state.active_window.is_some() {
        return Ok(Vec::new());
    }
    let remembered = state
        .focus_history_on(output)
        .and_then(|history| history.current)
        .filter(|id| {
            state
                .window(*id)
                .is_some_and(|window| window.output() == output && state.is_window_visible(window))
        });
    let target = remembered
        .or_else(|| state.tiled_window_ids(output).first().copied())
        .or_else(|| {
            state
                .windows
                .values()
                .find(|window| window.output() == output && state.is_window_visible(window))
                .map(crate::observed::Window::id)
        });
    state.request_focus(target)?;
    state.focus_choice = Some(output);
    Ok(vec![
        target.map_or(Effect::FocusOutput { output }, |window| {
            Effect::FocusWindow { window }
        }),
    ])
}

pub(super) fn neighbor_output_in_direction(
    state: &Session,
    from: OutputId,
    direction: CardinalDirection,
) -> Option<OutputId> {
    let from_area = state.output_work_area(from)?;
    let (cx, cy) = from_area.center();
    let mut best: Option<(i64, i64, OutputId)> = None;
    for output in &state.outputs {
        if output.id == from || !state.scope_contains(output.id) {
            continue;
        }
        let Some(area) = state.output_work_area(output.id) else {
            continue;
        };
        let (ox, oy) = area.center();
        let (along, across) = match direction {
            CardinalDirection::Left => (cx - ox, (oy - cy).abs()),
            CardinalDirection::Right => (ox - cx, (oy - cy).abs()),
            CardinalDirection::Up => (cy - oy, (ox - cx).abs()),
            CardinalDirection::Down => (oy - cy, (ox - cx).abs()),
        };
        if along <= 0 {
            continue;
        }
        let candidate = (along, across, output.id);
        if best.is_none_or(|best| (candidate.0, candidate.1) < (best.0, best.1)) {
            best = Some(candidate);
        }
    }
    best.map(|(_, _, id)| id)
}

/// Observed frames are for navigation only. Layout placements can be written back.
pub(super) fn focus_candidates(
    state: &Session,
    output: OutputId,
) -> Result<Vec<Placement>, CoreError> {
    if state.policy.tiling_enabled {
        return state.placements_for_output(output);
    }
    Ok(state
        .windows
        .values()
        .filter(|window| {
            window.output() == output
                && state.is_window_visible(window)
                && !window.observed.own_process.is_known_true()
        })
        .filter_map(|window| {
            Some(Placement {
                window: window.id(),
                frame: window.observed.frame?,
            })
        })
        .collect())
}

pub(super) fn focus_window_on_output(
    state: &mut Session,
    output: OutputId,
    reference_center: (i64, i64),
) -> Result<Vec<Effect>, CoreError> {
    let placements = focus_candidates(state, output)?;
    // Preserve FocusOutput for an empty desktop, but never fall back to an
    // ineligible visible window when navigating observed frames.
    if !state.policy.tiling_enabled
        && placements.is_empty()
        && state
            .windows
            .values()
            .any(|w| w.output() == output && state.is_window_visible(w))
    {
        return Ok(Vec::new());
    }
    let closest = placements
        .iter()
        .min_by_key(|placement| {
            let (px, py) = placement.frame.center();
            let dx = px - reference_center.0;
            let dy = py - reference_center.1;
            dx * dx + dy * dy
        })
        .map(|placement| placement.window);
    let target = closest
        .or_else(|| {
            state
                .focus_history_on(output)
                .and_then(|history| history.current)
                .filter(|id| {
                    state
                        .window(*id)
                        .is_some_and(|w| w.output() == output && state.is_window_visible(w))
                })
        })
        .or_else(|| {
            state
                .windows
                .values()
                .find(|w| w.output() == output && state.is_window_visible(w))
                .map(crate::observed::Window::id)
        });
    // A refused direction must preserve a minimized monitor selection.
    // With no selection, an empty desktop still needs an initial focus choice.
    if target.is_none()
        && state.selected_minimized_output().is_some()
        && !state
            .windows
            .values()
            .any(|window| window.output() == output)
    {
        return Ok(vec![Effect::FocusOutput { output }]);
    }
    state.request_focus(target)?;
    state.focus_choice = Some(output);
    Ok(vec![
        target.map_or(Effect::FocusOutput { output }, |window| {
            Effect::FocusWindow { window }
        }),
    ])
}
