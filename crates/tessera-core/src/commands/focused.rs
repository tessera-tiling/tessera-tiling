// SPDX-License-Identifier: GPL-3.0-or-later
//! Arms that act on the focused window: zoom, the scratchpad and saving its rule.

use super::Effect;
use super::targets::{active_window, excluded_focus, frame_effects, leave_if_excluded};
use crate::error::CoreError;
use crate::model::Session;

pub(super) fn save_focused_window_rule(state: &Session) -> Result<Vec<Effect>, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(vec![Effect::LeaveUntouched { output }]);
    }
    let window = self::active_window(state)?;
    let _snapshot = state
        .window(window)
        .ok_or(CoreError::UnknownWindow(window))?;
    Ok(vec![Effect::SaveFocusedWindowRule { window }])
}

pub(super) fn toggle_zoom_focused(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    let window = self::active_window(state)?;
    let output = state
        .window(window)
        .ok_or(CoreError::UnknownWindow(window))?
        .output();
    if let Some(effects) = leave_if_excluded(state, output) {
        return Ok(effects);
    }
    if state.zoomed_window == Some(window) {
        state.zoomed_window = None;
    } else {
        state.zoomed_window = Some(window);
    }
    frame_effects(state, &[output])
}

pub(super) fn assign_scratchpad(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    let window = self::active_window(state)?;
    let output = state
        .window(window)
        .ok_or(CoreError::UnknownWindow(window))?
        .output();
    state
        .window_mut(window)
        .ok_or(CoreError::UnknownWindow(window))?
        .model
        .set_user_float(true);
    state.scratchpad_window = Some(window);
    state.scratchpad_visible = true;
    frame_effects(state, &[output])
}

pub(super) fn toggle_scratchpad(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    let window = state.scratchpad_window.ok_or(CoreError::NoActiveWindow)?;
    let snapshot = state
        .window(window)
        .ok_or(CoreError::UnknownWindow(window))?;
    let output = state.focused_output().unwrap_or_else(|| snapshot.output());
    if state.scratchpad_visible {
        state.scratchpad_visible = false;
        return Ok(vec![Effect::MinimizeWindow { window }]);
    }
    state.scratchpad_visible = true;
    let work_area = state
        .output_work_area(output)
        .ok_or(CoreError::UnknownOutput(output))?;
    let width = ((u64::from(work_area.width()) * 75) / 100).max(1) as u32;
    let height = ((u64::from(work_area.height()) * 70) / 100).max(1) as u32;
    let x =
        work_area.x() + i32::try_from((work_area.width().saturating_sub(width)) / 2).unwrap_or(0);
    let y =
        work_area.y() + i32::try_from((work_area.height().saturating_sub(height)) / 2).unwrap_or(0);
    let frame = crate::geometry::Rect::new(x, y, width, height).unwrap_or(work_area);
    let workspace = state.workspace;
    let operation =
        state.move_window_to_workspace(window, workspace, crate::observed::MoveOrigin::User)?;
    Ok(vec![
        Effect::SetWindowWorkspace {
            window,
            workspace,
            operation: operation.clone(),
        },
        Effect::ApplyFrames {
            output,
            placements: vec![crate::layout::Placement { window, frame }],
        },
        Effect::AfterMove {
            movement: crate::observed::WindowMove::Workspace {
                window,
                workspace,
                operation,
            },
            effect: Box::new(Effect::FocusWindow { window }),
        },
    ])
}
