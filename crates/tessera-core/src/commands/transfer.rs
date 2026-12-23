// SPDX-License-Identifier: GPL-3.0-or-later
//! Commands that move a window to another output or workspace.

use super::*;

/// The workspace count the backend reported, or the topology error.
pub(super) fn workspace_count(state: &Session) -> Result<u32, CoreError> {
    state
        .workspace_count()
        .ok_or(CoreError::WorkspaceTopologyUnavailable)
}

/// Rejects a workspace the backend did not list. The ids need not run from 0 without a gap: a
/// Windows desktop keeps its id when another one closes.
pub(super) fn check_workspace(state: &Session, workspace: WorkspaceId) -> Result<(), CoreError> {
    workspace_count(state)?;
    if state.workspaces.iter().any(|known| known.id == workspace) {
        Ok(())
    } else {
        Err(CoreError::InvalidWorkspace(workspace.raw()))
    }
}

pub(super) fn move_window(
    state: &mut Session,
    window: WindowId,
    output: OutputId,
) -> Result<Vec<Effect>, CoreError> {
    let previous = state
        .window(window)
        .ok_or(CoreError::UnknownWindow(window))?
        .output();

    if previous == output {
        return Ok(Vec::new());
    }

    state.move_window_to_output(window, output)?;

    let mut targets = Vec::with_capacity(2);
    for candidate in [previous, output] {
        if state.scope_contains(candidate) && !targets.contains(&candidate) {
            targets.push(candidate);
        }
    }

    // Ahead of the frames: the transfer is what moves a floating window, and
    // the only effect left when tiling is off.
    let mut effects = vec![Effect::MoveWindowToOutput { window, output }];
    effects.extend(frame_effects(state, &targets)?);
    Ok(effects)
}

/// The per-window output move; focus goes along when
/// `follow_monitor_thrown_windows` asks for it.
pub(super) fn move_window_to_output(
    state: &mut Session,
    window: WindowId,
    output: OutputId,
) -> Result<Vec<Effect>, CoreError> {
    let mut effects = move_window(state, window, output)?;
    if state.policy.follow_monitor_thrown_windows && !effects.is_empty() {
        effects.extend(super::windows::focus_window(state, window)?);
    }
    Ok(effects)
}

pub(super) fn throw_screen(
    state: &mut Session,
    target: ScreenTarget,
) -> Result<Vec<Effect>, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(vec![Effect::LeaveUntouched { output }]);
    }
    let window = active_window(state)?;
    let output = resolve_screen(state, target)?;
    if let Some(effects) = leave_if_excluded(state, output) {
        return Ok(effects);
    }
    if state
        .window(window)
        .is_some_and(|window| window.output() == output)
    {
        return Ok(Vec::new());
    }
    let effects = move_window(state, window, output)?;
    state.forget_window_focus(window);
    state.request_focus(Some(window))?;
    Ok(effects)
}

pub(super) fn throw_workspace(
    state: &mut Session,
    target: WorkspaceTarget,
) -> Result<Vec<Effect>, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(vec![Effect::LeaveUntouched { output }]);
    }
    let window = active_window(state)?;
    let snapshot = state
        .window(window)
        .ok_or(CoreError::UnknownWindow(window))?;
    let source = state
        .effective_membership(snapshot)
        .workspace_or(state.workspace)
        .raw();
    let count = workspace_count(state)?;
    check_workspace(state, WorkspaceId::new(source))?;
    let index = match target {
        WorkspaceTarget::Index(index) => index,
        WorkspaceTarget::Left => match source.checked_sub(1) {
            Some(index) => index,
            None => return Ok(Vec::new()),
        },
        WorkspaceTarget::Right => match source.checked_add(1) {
            Some(index) if index < count => index,
            _ => return Ok(Vec::new()),
        },
    };
    if index >= count {
        return Err(CoreError::InvalidWorkspace(index));
    }
    if index == source {
        return Ok(Vec::new());
    }
    relocate_to_workspace(state, window, WorkspaceId::new(index))
}

/// Moves one named window to `workspace`; a window already there is a no-op.
pub(super) fn move_window_to_workspace(
    state: &mut Session,
    window: WindowId,
    workspace: WorkspaceId,
) -> Result<Vec<Effect>, CoreError> {
    let snapshot = state
        .window(window)
        .ok_or(CoreError::UnknownWindow(window))?;
    let source = state
        .effective_membership(snapshot)
        .workspace_or(state.workspace);
    check_workspace(state, source)?;
    check_workspace(state, workspace)?;
    if workspace == source {
        return Ok(Vec::new());
    }
    relocate_to_workspace(state, window, workspace)
}

/// Shared tail of the throw and of the per-window move; the caller has
/// validated the window, the topology and that `workspace` differs from the
/// window's current one.
fn relocate_to_workspace(
    state: &mut Session,
    window: WindowId,
    workspace: WorkspaceId,
) -> Result<Vec<Effect>, CoreError> {
    let snapshot = state
        .window(window)
        .ok_or(CoreError::UnknownWindow(window))?;
    let source = state
        .effective_membership(snapshot)
        .workspace_or(state.workspace)
        .raw();
    let output = snapshot.output();
    if state.spans_workspaces(output) {
        return Err(CoreError::OutputWithoutWorkspaces(output));
    }
    state.move_window_to_workspace(window, workspace)?;
    state.forget_window_focus(window);
    // A sticky window stays visible on every desktop, so it keeps the focus.
    if !state
        .window(window)
        .is_some_and(|snapshot| state.is_window_visible(snapshot))
    {
        state.request_focus(None)?;
    }
    let mut effects = vec![Effect::SetWindowWorkspace { window, workspace }];
    // The window always reaches the destination. macOS follows the focused
    // window to the space it moved to, so the active space follows it too;
    // X11 does not move the user on its own, so the activation is explicit.
    effects.push(Effect::ActivateWorkspace { workspace });
    if !state.policy.follow_space_thrown_windows {
        // The user does not stay there: focus is returned to the
        // source space one second later, so the throw is seen first.
        effects.push(Effect::ActivateWorkspaceAfter {
            workspace: WorkspaceId::new(source),
            waiting_on: workspace,
            delay: THROWN_WINDOW_RETURN_DELAY,
        });
    }
    effects.extend(frame_effects(state, &[output])?);
    Ok(effects)
}
