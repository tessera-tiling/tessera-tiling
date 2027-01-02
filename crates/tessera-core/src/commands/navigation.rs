// SPDX-License-Identifier: GPL-3.0-or-later
//! Focus and swap commands: main pane, directions, circular order and screens.

use super::*;

/// Focuses the first eligible window, toggling back to the preceding focus.
pub(super) fn focus_main(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    if state.active_window.is_none() {
        return focus_screen(state, ScreenTarget::Index(0));
    }
    let window = active_window(state)?;
    let output = state
        .window(window)
        .map(crate::observed::Window::output)
        .ok_or(CoreError::UnknownWindow(window))?;
    if let Some(effects) = leave_if_excluded(state, output) {
        return Ok(effects);
    }
    let windows = state.tiled_window_ids(output);
    let main = *windows.first().ok_or(CoreError::NoTiledWindows)?;
    let previous = state
        .focus_history_on(output)
        .and_then(|history| history.previous)
        .filter(|id| windows.contains(id));
    let target = if window == main {
        previous.unwrap_or(main)
    } else {
        main
    };
    state.request_focus(Some(target))?;
    Ok(vec![Effect::FocusWindow { window: target }])
}

/// Swaps only a focused window on an in-scope output.
///
/// An out-of-scope focus returns `LeaveUntouched` without reordering the global
/// window vector. A one-window output has no neighbor. Layouts with overlapping
/// frames (notably `Maximized` and repeated `TwoPane` secondary panes) can
/// likewise have no neighbor in any direction because their centers coincide;
/// these cases return `NoWindowInDirection` rather than guessing.
pub(super) fn swap_focused(
    state: &mut Session,
    direction: Direction,
) -> Result<Vec<Effect>, CoreError> {
    let window = active_window(state)?;
    let output = state
        .window(window)
        .map(crate::observed::Window::output)
        .ok_or(CoreError::UnknownWindow(window))?;
    if let Some(effects) = leave_if_excluded(state, output) {
        return Ok(effects);
    }
    let placements = state.placements_for_output(output)?;
    let neighbor = neighbor_in_direction(&placements, window, direction)
        .ok_or(CoreError::NoWindowInDirection(direction))?;

    let mut effects = swap_on_output(state, output, window, neighbor)?;
    effects.push(Effect::FocusWindow { window });
    Ok(effects)
}

/// Swaps two windows of `output` and gives its new frames.
fn swap_on_output(
    state: &mut Session,
    output: OutputId,
    left: WindowId,
    right: WindowId,
) -> Result<Vec<Effect>, CoreError> {
    rearrange(state, Some(output), |state| {
        swap_window_order(state, left, right)?;
        Ok(Target::InScope(vec![output]))
    })
    .map_err(|error| error.exchange(state, output, &[left, right]))
}

/// Cycles focus forward (clockwise) or backward (counter-clockwise) on the active output.
pub(super) fn focus_circular(
    state: &mut Session,
    direction: Direction,
) -> Result<Vec<Effect>, CoreError> {
    let target = match circular_step(state, direction)? {
        CircularStep::Done(effects) => return Ok(effects),
        CircularStep::Step { next, .. } => next,
    };
    state.request_focus(Some(target))?;
    Ok(vec![Effect::FocusWindow { window: target }])
}

/// Swaps the focused window with its circular neighbor on the active output.
pub(super) fn swap_circular(
    state: &mut Session,
    direction: Direction,
) -> Result<Vec<Effect>, CoreError> {
    let (output, current, neighbor) = match circular_step(state, direction)? {
        CircularStep::Done(effects) => return Ok(effects),
        CircularStep::Step {
            output,
            current,
            next,
        } => (output, current, next),
    };
    swap_on_output(state, output, current, neighbor)
}

/// Where a circular focus or swap command lands.
enum CircularStep {
    /// The command already finished with these effects.
    Done(Vec<Effect>),
    /// `current` is the focus and `next` its neighbor in `direction`.
    Step {
        output: OutputId,
        current: WindowId,
        next: WindowId,
    },
}

/// Shared start of [`focus_circular`] and [`swap_circular`].
///
/// An out-of-scope focus is left alone, an output without windows is a no-op,
/// and a focus outside the navigation order moves to its first window instead
/// of stepping.
fn circular_step(state: &mut Session, direction: Direction) -> Result<CircularStep, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(CircularStep::Done(vec![Effect::LeaveUntouched { output }]));
    }
    let Some(output) = state
        .focused_output()
        .or_else(|| state.tiled_outputs().into_iter().next())
    else {
        return Ok(CircularStep::Done(Vec::new()));
    };
    let windows = bsp_navigation_order(state, output);
    if windows.is_empty() {
        return Ok(CircularStep::Done(Vec::new()));
    }
    if !state
        .active_window
        .is_some_and(|window| windows.contains(&window))
    {
        let window = windows[0];
        state.request_focus(Some(window))?;
        return Ok(CircularStep::Done(vec![Effect::FocusWindow { window }]));
    }
    let current = state.active_window.unwrap_or(windows[0]);
    let pos = windows
        .iter()
        .position(|window| *window == current)
        .unwrap_or(0);
    let forward = match direction {
        Direction::Clockwise | Direction::Right | Direction::Down => true,
        Direction::CounterClockwise | Direction::Left | Direction::Up => false,
    };
    Ok(CircularStep::Step {
        output,
        current,
        next: windows[wrap_step(pos, windows.len(), forward)],
    })
}

fn bsp_navigation_order(state: &Session, output: OutputId) -> Vec<WindowId> {
    let eligible = state.tiled_window_ids(output);
    let mut order = state
        .areas
        .get(&state.area_key(state.workspace, output))
        .and_then(|area| area.bsp.as_ref())
        .filter(|_| state.effective(Some(output)).layout() == LayoutId::Bsp)
        .map(|tree| {
            tree.windows()
                .into_iter()
                .filter(|id| eligible.contains(id))
                .collect::<Vec<_>>()
        })
        .unwrap_or(eligible);
    let to_minimize = windows_to_minimize_for_output(state, output);
    order.retain(|id| !to_minimize.contains(id));
    order
}

/// Nearest tiled window in `direction`, ranked by travel along the direction
/// first and lateral misalignment second.
///
/// The focused screen is asked for its next window in a direction; the
/// stateless core derives the same answer from the current placements.
fn neighbor_in_direction(
    placements: &[Placement],
    window: WindowId,
    direction: Direction,
) -> Option<WindowId> {
    let current = placements
        .iter()
        .find(|placement| placement.window == window)?
        .frame;
    let (current_x, current_y) = current.center();

    let mut best: Option<(i64, i64, WindowId)> = None;
    for placement in placements
        .iter()
        .filter(|placement| placement.window != window)
    {
        let (x, y) = placement.frame.center();
        let (along, across) = match direction {
            Direction::Left => (current_x - x, (y - current_y).abs()),
            Direction::Right => (x - current_x, (y - current_y).abs()),
            Direction::Up => (current_y - y, (x - current_x).abs()),
            Direction::Down => (y - current_y, (x - current_x).abs()),
            Direction::Clockwise | Direction::CounterClockwise => return None,
        };
        if along <= 0 {
            continue;
        }

        let candidate = (along, across, placement.window);
        if best.is_none_or(|best| (candidate.0, candidate.1) < (best.0, best.1)) {
            best = Some(candidate);
        }
    }

    best.map(|(_, _, window)| window)
}

/// Swaps two windows: inside one output their places, across two outputs also the outputs.
///
/// No window enters or leaves an output that the tiling scope excludes.
pub(super) fn swap_windows(
    state: &mut Session,
    left: WindowId,
    right: WindowId,
) -> Result<Vec<Effect>, CoreError> {
    let snapshot = |id| state.window(id).ok_or(CoreError::UnknownWindow(id));
    let (one, two) = (snapshot(left)?, snapshot(right)?);
    let (from, to) = (one.output(), two.output());
    if from == to {
        return rearrange(state, Some(from), |state| {
            swap_window_order(state, left, right)?;
            Ok(Target::InScope(state.tiled_outputs()))
        })
        .map_err(|error| error.exchange(state, from, &[left, right]));
    }
    if let Some(effects) = leave_if_excluded(state, from).or_else(|| leave_if_excluded(state, to)) {
        return Ok(effects);
    }
    if !state.is_window_tiled(one) || !state.is_window_tiled(two) {
        return Ok(Vec::new());
    }
    let mut effects = trade_outputs(state, from, to, left, right)?;
    let mut outputs = state.tiled_outputs();
    outputs.retain(|output| [from, to].contains(output));
    for output in &outputs {
        require_room(state, *output)
            .map_err(|error| error.exchange(state, *output, &[left, right]))?;
    }
    effects.extend(frame_effects(state, &outputs)?);
    Ok(effects)
}

pub(super) fn trade_outputs(
    state: &mut Session,
    from: OutputId,
    to: OutputId,
    left: WindowId,
    right: WindowId,
) -> Result<Vec<Effect>, CoreError> {
    state.sync_bsp_trees();
    let workspace = state.workspace;
    let trades = [(from, left, right), (to, right, left)];
    let ranks = trades.map(|(output, leaves, arrives)| {
        state
            .area_members(workspace, output)
            .into_iter()
            .map(|id| if id == leaves { arrives } else { id })
            .collect::<Vec<_>>()
    });
    let mut effects = Vec::new();
    for ((output, leaves, arrives), rank) in trades.into_iter().zip(ranks) {
        let operation =
            state.move_window_to_output(arrives, output, crate::observed::MoveOrigin::User)?;
        let area = state
            .areas
            .entry(state.area_key(workspace, output))
            .or_default();
        area.rank = rank;
        if let Some(tree) = &mut area.bsp {
            tree.replace_window(leaves, arrives);
        }
        effects.push(Effect::MoveWindowToOutput {
            window: arrives,
            output,
            operation,
        });
    }
    Ok(effects)
}

/// Swaps the tiling order of two windows, which is what layouts consume.
///
/// A window the state does not know is an error, never a silent no-op.
pub(super) fn swap_window_order(
    state: &mut Session,
    left: WindowId,
    right: WindowId,
) -> Result<(), CoreError> {
    let left_output = state
        .window(left)
        .ok_or(CoreError::UnknownWindow(left))?
        .output();
    let right_output = state
        .window(right)
        .ok_or(CoreError::UnknownWindow(right))?
        .output();

    if left != right
        && let Some(main) = state.tiled_window_ids(left_output).first()
        && (*main == left || *main == right)
    {
        state
            .areas
            .entry(state.area_key(state.workspace, left_output))
            .or_default()
            .previous_main = Some(*main);
    }
    let swap_in_tree =
        left_output == right_output && state.effective(Some(left_output)).layout() == LayoutId::Bsp;
    // The tree that places the output is the active workspace's, whichever
    // workspace a sticky window reports; reconcile it before reordering, or a
    // tree built after the swap would be swapped back.
    if swap_in_tree {
        state.sync_bsp_trees();
    }
    if left_output == right_output {
        let mut members = state.area_members(state.workspace, left_output);
        if let (Some(li), Some(ri)) = (
            members.iter().position(|id| *id == left),
            members.iter().position(|id| *id == right),
        ) {
            members.swap(li, ri);
            state
                .areas
                .entry(state.area_key(state.workspace, left_output))
                .or_default()
                .rank = members;
        }
    }
    if swap_in_tree
        && let Some(tree) = state
            .areas
            .get_mut(&state.area_key(state.workspace, left_output))
            .and_then(|area| area.bsp.as_mut())
    {
        tree.swap_windows(left, right);
    }
    Ok(())
}

pub(super) fn swap_main(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(vec![Effect::LeaveUntouched { output }]);
    }
    let window = active_window(state)?;
    let output = state.focused_output().ok_or(CoreError::NoActiveWindow)?;
    let windows = state.tiled_window_ids(output);
    if !windows.contains(&window) {
        return Err(CoreError::NoTiledWindows);
    }
    let main = *windows.first().ok_or(CoreError::NoTiledWindows)?;
    let target = if window != main {
        main
    } else {
        match state
            .areas
            .get(&state.area_key(state.workspace, output))
            .and_then(|area| area.previous_main)
            .filter(|id| *id != main && windows.contains(id))
        {
            Some(window) => window,
            None => return Ok(Vec::new()),
        }
    };
    let mut effects = swap_on_output(state, output, window, target)?;
    effects.push(Effect::FocusWindow { window });
    Ok(effects)
}

/// Moves focus to the nearest window in a 2D cardinal direction, jumping monitors at edges.
pub(super) fn focus_cardinal(
    state: &mut Session,
    direction: CardinalDirection,
) -> Result<Vec<Effect>, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(vec![Effect::LeaveUntouched { output }]);
    }
    // The active window can still be on another monitor than the one that the keys selected.
    if let Some(output) = state.selected_minimized_output() {
        let Some(next_output) = neighbor_output_in_direction(state, output, direction) else {
            return Ok(Vec::new());
        };
        let ref_center = state
            .output_work_area(output)
            .map(Rect::center)
            .unwrap_or((0, 0));
        return focus_window_on_output(state, next_output, ref_center);
    }
    if state.active_window.is_none() {
        let Some(output) = state
            .focused_output()
            .or_else(|| state.tiled_outputs().into_iter().next())
        else {
            return Ok(Vec::new());
        };
        let ref_center = state
            .output_work_area(output)
            .map(Rect::center)
            .unwrap_or((0, 0));
        return focus_window_on_output(state, output, ref_center);
    }
    let window = active_window(state)?;
    let output = state
        .window(window)
        .map(crate::observed::Window::output)
        .ok_or(CoreError::UnknownWindow(window))?;
    let placements = focus_candidates(state, output)?;
    if let Some(target) = neighbor_in_direction(&placements, window, direction.into()) {
        state.request_focus(Some(target))?;
        return Ok(vec![Effect::FocusWindow { window: target }]);
    }
    if let Some(next_output) = neighbor_output_in_direction(state, output, direction) {
        let ref_center = placements
            .iter()
            .find(|p| p.window == window)
            .map(|p| p.frame)
            .or_else(|| state.window(window).and_then(|w| w.observed.frame))
            .or_else(|| state.output_work_area(output))
            .map(Rect::center)
            .unwrap_or((0, 0));
        return focus_window_on_output(state, next_output, ref_center);
    }
    Ok(Vec::new())
}

/// Swaps the focused window with its 2D cardinal neighbor, or moves it across monitors at edges.
pub(super) fn swap_cardinal(
    state: &mut Session,
    direction: CardinalDirection,
) -> Result<Vec<Effect>, CoreError> {
    let window = active_window(state)?;
    let output = state
        .window(window)
        .map(crate::observed::Window::output)
        .ok_or(CoreError::UnknownWindow(window))?;
    if let Some(effects) = leave_if_excluded(state, output) {
        return Ok(effects);
    }
    let placements = state.placements_for_output(output)?;
    if let Some(neighbor) = neighbor_in_direction(&placements, window, direction.into()) {
        let mut effects = swap_on_output(state, output, window, neighbor)?;
        effects.push(Effect::FocusWindow { window });
        return Ok(effects);
    }
    if let Some(next_output) = neighbor_output_in_direction(state, output, direction) {
        return move_window_to_output(state, window, next_output);
    }
    Err(CoreError::NoWindowInDirection(direction.into()))
}

/// Focuses the previously focused window from focus history.
pub(super) fn focus_previous_window(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(vec![Effect::LeaveUntouched { output }]);
    }
    let Some(output) = state
        .focused_output()
        .or_else(|| state.tiled_outputs().into_iter().next())
    else {
        return Ok(Vec::new());
    };
    let Some(target) = state
        .focus_history_on(output)
        .and_then(|history| history.previous)
        .filter(|id| {
            Some(*id) != state.active_window
                && state
                    .window(*id)
                    .is_some_and(|w| state.is_window_visible(w))
        })
    else {
        return Ok(Vec::new());
    };
    state.request_focus(Some(target))?;
    Ok(vec![Effect::FocusWindow { window: target }])
}

/// Focuses the most recently used window other than the currently active one.
pub(super) fn focus_mru_back(state: &mut Session) -> Result<Vec<Effect>, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(vec![Effect::LeaveUntouched { output }]);
    }
    let Some(target) = state.mru.iter().copied().find(|id| {
        Some(*id) != state.active_window
            && state
                .window(*id)
                .is_some_and(|w| state.scope_contains(w.output()) && state.is_focus_candidate(w))
    }) else {
        return Ok(Vec::new());
    };
    state.request_focus(Some(target))?;
    Ok(vec![Effect::FocusWindow { window: target }])
}

/// Cycles focus among windows sharing the focused window's application class.
pub(super) fn focus_next_same_app(
    state: &mut Session,
    forward: bool,
) -> Result<Vec<Effect>, CoreError> {
    if let Some(output) = excluded_focus(state)? {
        return Ok(vec![Effect::LeaveUntouched { output }]);
    }
    let current = active_window(state)?;
    let Some(class) = state
        .window(current)
        .map(|w| w.observed.identity.class.trim())
        .filter(|c| !c.is_empty())
        .map(str::to_owned)
    else {
        return Ok(Vec::new());
    };
    let same_app: Vec<WindowId> = state
        .windows
        .values()
        .filter(|w| {
            (w.id() == current || state.is_focus_candidate(w))
                && state.scope_contains(w.output())
                && w.observed
                    .identity
                    .class
                    .trim()
                    .eq_ignore_ascii_case(&class)
        })
        .map(crate::observed::Window::id)
        .collect();
    if same_app.len() <= 1 {
        return Ok(Vec::new());
    }
    let pos = same_app.iter().position(|id| *id == current).unwrap_or(0);
    let target = same_app[wrap_step(pos, same_app.len(), forward)];
    state.request_focus(Some(target))?;
    Ok(vec![Effect::FocusWindow { window: target }])
}
