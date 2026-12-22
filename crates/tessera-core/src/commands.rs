// SPDX-License-Identifier: GPL-3.0-or-later
//! Commands, effects, and the pure reducer for Tessera.
//!
//! [`apply_command`] is a pure state transition: it validates, mutates a copy of
//! [`Session`], and returns the [`Effect`] list an adapter must perform. When
//! it returns [`CoreError`] the caller's state is guaranteed to be untouched,
//! because the mutation only commits after the whole command succeeded.
//!
//! Effects describe observable outcomes, never protocol details: no atoms, no
//! XIDs beyond [`WindowId`], no GTK objects.
//!
//! # Scope discipline
//!
//! `Session::scope` limits which outputs the policy may touch. Every command
//! that acts on the *focused* window resolves its output first: when that output
//! is outside the scope, the command writes nothing (no layout, option, float,
//! order, or focus change) and returns
//! `[Effect::LeaveUntouched { output }]`, which is an accepted result rather
//! than an error. Without that guard, a later widening of the scope would
//! reveal geometry the user never saw applied.
//!
//! Shared mode has one option set for every output, so it is the one place a
//! command can change the policy while the focus sits on an excluded output;
//! it is guarded the same way. With no focused window at all, a shared-mode
//! option command updates the shared slot and retiles the in-scope outputs.

use std::time::Duration;

use crate::actions::{CustomCommand, MainPaneCommand};
pub use crate::error::CoreError;
use crate::geometry::Rect;
pub use crate::geometry::{CardinalDirection, Direction};
use crate::layout::{LayoutId, LayoutOptions, Placement, WindowId};
use crate::model::{
    ArrangementMode, LayoutMemory, LayoutSlot, OutputId, RememberedLayout, Session, SlotLayout,
    TilingScope, WorkspaceId,
};
use crate::window_limit::windows_to_minimize_for_output;

mod effect;
mod focused;
mod layouts;
mod memory;
mod navigation;
mod routing;
mod screens;
mod session;
mod targets;
mod transfer;
mod windows;
pub use effect::Effect;
use focused::{
    assign_scratchpad, save_focused_window_rule, toggle_scratchpad, toggle_zoom_focused,
};
use layouts::*;
use memory::*;
use navigation::*;
pub use routing::{
    CommandRoute, CompletionNow, CompletionPrev, Next, OutputAction, OutputState, arbitrate_output,
    command_route, completion, keep_deferred,
};
use screens::*;
use session::*;
use targets::{
    Target, active_window, crowded_output, excluded_focus, excluded_target, frame_effects,
    leave_if_excluded, size_effects, target_effects, wrap_step,
};
use transfer::*;
use windows::*;

/// Lower bound for the main pane ratio.
///
/// `layout::compute_layout` only accepts a ratio strictly inside `(0, 1)`, so
/// the reducer clamps well before the open bound and a clamped value always
/// stays a valid layout request.
pub const MIN_MAIN_RATIO: f64 = MAIN_RATIO_PERCENT_BOUNDS.0 as f64 / 100.0;

/// Upper bound for the main pane ratio; see [`MIN_MAIN_RATIO`].
pub const MAX_MAIN_RATIO: f64 = MAIN_RATIO_PERCENT_BOUNDS.1 as f64 / 100.0;

/// The whole percentages a main pane ratio accepts, as the Preferences window offers them.
pub const MAIN_RATIO_PERCENT_BOUNDS: (u32, u32) = (5, 95);

/// Clamps a requested main pane ratio into [`MIN_MAIN_RATIO`], [`MAX_MAIN_RATIO`].
///
/// The single place the bounds apply: the reducer and every boundary that
/// receives a ratio (scripts, MCP) use it. The caller rejects NaN first.
#[must_use]
pub fn clamp_main_ratio(ratio: f64) -> f64 {
    ratio.clamp(MIN_MAIN_RATIO, MAX_MAIN_RATIO)
}

/// How long the user stays on the destination space before a thrown window
/// brings them back to the source space.
///
/// The user is switched back one second after the throw, so the move is seen
/// before the user is taken back. The core never schedules anything: it states
/// the delay and the adapter owns the clock.
pub const THROWN_WINDOW_RETURN_DELAY: Duration = Duration::from_secs(1);
/// Delay before remembered-layout changes are written; later changes join
/// the same save.
pub const REMEMBERED_LAYOUT_SAVE_DELAY: Duration = Duration::from_millis(500);

/// Connected screen targets. Indices are zero-based in `Session::ordered_outputs`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScreenTarget {
    Next,
    Previous,
    Index(u32),
    Output(OutputId),
}

/// Global workspace targets. Indices are zero-based; relative moves do not wrap.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkspaceTarget {
    Left,
    Right,
    Index(u32),
}

/// Default direction for an undirected focused-window swap.
pub const DEFAULT_SWAP_DIRECTION: Direction = Direction::Clockwise;

/// One user intent.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Registers a newly observed window.
    AddWindow(Box<crate::observed::Window>),
    /// Removes a window that is no longer managed.
    RemoveWindow(WindowId),
    /// Updates focus to a currently registered window, or clears it.
    SetActiveWindow(Option<WindowId>),
    /// Selects a layout for the shared arrangement or the focused output.
    ///
    /// Selecting a layout that is not in
    /// [`Session::configured_layouts`] is allowed: an explicit selection is
    /// intentional, and it only affects what the *next* [`Command::CycleLayout`]
    /// does (it restarts at the first or last configured entry).
    ///
    /// This **sets** the layout and never toggles back, even when it is
    /// already current: configuration load/reload, the preferences window and
    /// the tray all use it. The `select-<layout>-layout` shortcut uses
    /// [`Command::ToggleLayout`] instead.
    SelectLayout(LayoutId),
    /// `select-<layout>-layout` shortcut: selects the layout, or toggles back
    /// to the previously selected one when it is already current.
    ///
    /// Without a previous layout the request is a no-op. Upstream
    /// `ScreenManager.selectLayout`.
    ToggleLayout(LayoutId),
    /// Advances [`Session::configured_layouts`], wrapping at both ends.
    CycleLayout {
        forward: bool,
    },
    /// Directs a layout or pane command to a named output. Other commands are refused.
    OnOutput {
        output: OutputId,
        command: Box<Command>,
    },
    /// Swaps the focused window with its nearest neighbor in `direction`.
    SwapFocused {
        direction: Direction,
    },
    /// Cycles focus through windows in placement order.
    Focus(Direction),
    /// Swaps the focused window with its neighbor in placement order.
    Swap(Direction),
    /// Focuses the main pane of the focused window's output.
    FocusMain,
    /// Swaps with main, or restores the previous main when already focused there.
    SwapMain,
    FocusScreen(ScreenTarget),
    ThrowScreen(ScreenTarget),
    ThrowWorkspace(WorkspaceTarget),
    ToggleFocusFollowsMouse,
    ToggleNewWindowsToMain,
    Relaunch,
    ReevaluateWindows,
    ShowShortcuts,
    RestoreWindowPositions,
    DisplayLayoutHud,
    /// Forwards one of command1–command4 to the active layout owner.
    CustomLayoutCommand(CustomCommand),
    /// Swaps the position of two specific windows. Two tiled windows of different outputs trade
    /// their outputs too.
    SwapWindows {
        left: WindowId,
        right: WindowId,
    },
    /// Sets the main pane ratio explicitly.
    SetMainPaneRatio(f64),
    ShrinkMain,
    ExpandMain,
    IncreaseMainPaneCount,
    DecreaseMainPaneCount,
    /// Flips the focused window between tiled and floating.
    ToggleFloat,
    /// Flips the focused window between sticky (all workspaces) and pinned to the current workspace.
    ToggleSticky,
    MoveWindowToOutput {
        window: WindowId,
        output: OutputId,
    },
    /// Requests focus for one window. Unlike [`Command::SetActiveWindow`],
    /// which mirrors an observed focus change and is a no-op when nothing
    /// changed, this always emits [`Effect::FocusWindow`] so the backend can
    /// confirm it.
    FocusWindow(WindowId),
    /// Sets one window's floating state (idempotent; never toggles).
    SetWindowFloating {
        window: WindowId,
        floating: bool,
    },
    /// Sets one window's sticky state (idempotent; never toggles).
    SetWindowSticky {
        window: WindowId,
        sticky: bool,
    },
    /// Moves one window to a workspace (idempotent), without changing the
    /// active workspace choice of the user beyond what
    /// [`Command::ThrowWorkspace`] does.
    MoveWindowToWorkspace {
        window: WindowId,
        workspace: WorkspaceId,
    },
    SelectScope(TilingScope),
    SelectArrangement(ArrangementMode),
    SelectWorkspace(WorkspaceId),
    /// Chooses whether [`Command::SelectWorkspace`] swaps the layouts per
    /// workspace.
    ///
    /// Neither direction changes the current layout: turning the memory off
    /// promotes it to the global one, and turning it on keeps it on the
    /// current workspace instead of jumping to a saved entry.
    SetLayoutMemory(LayoutMemory),
    /// Sets a workspace's shared layout without replacing its output overrides.
    ///
    /// Under [`LayoutMemory::Global`] no workspace remembers a layout: the
    /// current workspace's choice only sets the layout on screen, and another
    /// workspace's changes nothing.
    SetWorkspaceLayout {
        workspace: WorkspaceId,
        layout: LayoutId,
    },
    /// Sets the layout one monitor shows for a workspace, leaving the other
    /// monitors alone. Each monitor then has a layout of its own, on whichever
    /// workspace the choice is made.
    SetWorkspaceOutputLayout {
        workspace: WorkspaceId,
        output: OutputId,
        layout: LayoutId,
    },
    /// Puts back the options of one slot after a projection or a restore,
    /// keeping its layout and its custom-layout choice. Nothing the user chose
    /// changes, so it saves nothing, clears no custom layout and owes no
    /// effect: the caller that projected the options recomputes the frames.
    RestoreSlotOptions {
        workspace: Option<WorkspaceId>,
        output: Option<OutputId>,
        options: LayoutOptions,
    },
    /// Puts back a whole slot entry from the configuration or from the
    /// remembered layouts. Like [`Command::RestoreSlotOptions`] it is not a
    /// choice and saves nothing, but a changed entry retiles the tiled outputs.
    RestoreSlot {
        workspace: Option<WorkspaceId>,
        output: Option<OutputId>,
        entry: SlotLayout,
    },
    /// Toggles global window tiling on or off.
    ToggleTiling,
    /// Enables global window tiling.
    EnableTiling,
    /// Disables global window tiling.
    DisableTiling,
    /// Increases the maximum tiled window count.
    IncreaseWindowMaxCount,
    /// Decreases the maximum tiled window count.
    DecreaseWindowMaxCount,
    /// Temporarily expands or restores the focused tiled window over its output work area.
    ToggleZoomFocused,
    /// Marks the focused window as the floating scratchpad drawer.
    AssignScratchpad,
    /// Shows or hides the assigned scratchpad window.
    ToggleScratchpad,
    /// Moves focus to the nearest window in a 2D cardinal direction, jumping monitors at edges.
    FocusCardinal(CardinalDirection),
    /// Swaps the focused window with its nearest 2D cardinal neighbor, or moves it across monitors at edges.
    SwapCardinal(CardinalDirection),
    /// Focuses the previously focused window from focus history.
    FocusPreviousWindow,
    /// Switches back to the previously active workspace.
    SelectPreviousWorkspace,
    /// Toggles presentation mode (silences HUD, hides scratchpad, applies smart gaps).
    TogglePresentationMode,
    /// Captures the active layout, options, splits, and weights as a named preset.
    SavePreset(String),
    /// Applies a previously saved named preset to the active workspace/output.
    ApplyPreset(String),
    /// Deletes a named layout preset.
    DeletePreset(String),
    /// Resets main pane ratio, weights, and BSP split ratios to equal defaults.
    EqualizeSplits,
    /// Flips the orientation of the BSP split above the focused window.
    FlipBspSplit,
    /// Sets the main pane count idempotently (must be >= 1).
    SetMainPaneCount(usize),
    /// Focuses the most recently used window other than the currently active one.
    FocusMruBack,
    /// Cycles focus among windows sharing the focused window's application class.
    FocusNextSameApp {
        forward: bool,
    },
    /// Saves a floating/workspace rule learned from the currently focused window.
    SaveFocusedWindowRule,
}

/// A command forwarded to the active custom layout: the closed set of
/// `command1`..`command4` and the native main-pane commands.
///
/// The adapter spells it (`AsRef<str>`) only at the worker boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ForwardedCommand {
    Custom(CustomCommand),
    MainPane(MainPaneCommand),
}

impl From<CustomCommand> for ForwardedCommand {
    fn from(command: CustomCommand) -> Self {
        Self::Custom(command)
    }
}

impl From<MainPaneCommand> for ForwardedCommand {
    fn from(command: MainPaneCommand) -> Self {
        Self::MainPane(command)
    }
}

impl AsRef<str> for ForwardedCommand {
    fn as_ref(&self) -> &str {
        match self {
            Self::Custom(command) => command.as_ref(),
            Self::MainPane(command) => command.as_ref(),
        }
    }
}

/// Saved portions of a successful transition.
#[derive(Debug, Default, PartialEq)]
pub struct Changed {
    pub policy: bool,
    pub layouts: bool,
    pub presets: bool,
    pub splits: bool,
    pub workspaces: std::collections::BTreeSet<crate::WorkspaceId>,
}

/// Effects and state differences produced together.
#[derive(Debug, PartialEq)]
pub struct Applied {
    pub effects: Vec<Effect>,
    pub changed: Changed,
}

impl Applied {
    /// Compare extension transitions by the same rules as native commands.
    pub fn between(before: &Session, after: &Session, effects: Vec<Effect>) -> Self {
        let mut changed = Changed {
            policy: before.policy != after.policy,
            presets: before.presets != after.presets,
            layouts: before.global_remembered_layouts != after.global_remembered_layouts,
            ..Changed::default()
        };
        for slot in before.layouts.keys().chain(after.layouts.keys()) {
            // Switching to independent mode seeds missing monitors from the shared
            // slot. These are defaults, not choices to restore at the next start.
            if before.policy.arrangement != after.policy.arrangement
                && slot.output.is_some()
                && !before.layouts.contains_key(slot)
                && after.layouts.get(slot).is_some_and(|entry| {
                    let shared = before.effective(None);
                    entry.layout() == shared.layout() && entry.options == shared.options
                })
            {
                continue;
            }
            if before.layouts.get(slot) != after.layouts.get(slot) {
                changed.layouts = true;
                changed
                    .workspaces
                    .insert(slot.workspace.unwrap_or(after.workspace));
            }
        }
        for key in before.areas.keys().chain(after.areas.keys()) {
            let splits =
                |area: &&crate::model::Area| !area.weights.is_empty() || area.bsp.is_some();
            if before
                .areas
                .get(key)
                .filter(splits)
                .map(|a| (&a.weights, &a.bsp))
                != after
                    .areas
                    .get(key)
                    .filter(splits)
                    .map(|a| (&a.weights, &a.bsp))
            {
                changed.splits = true;
                changed.workspaces.insert(key.0);
            }
        }
        Self { effects, changed }
    }
}

/// Applies a command atomically.
pub fn apply_command(state: &mut Session, command: Command) -> Result<Applied, CoreError> {
    let mut candidate = state.clone();
    let effects = reduce(&mut candidate, command)?;
    let applied = Applied::between(state, &candidate, effects);
    *state = candidate;
    Ok(applied)
}

/// Whether only an extension runs `command`: the reducer leaves it
/// [`CoreError::Unhandled`]. Matched without wildcards, so a new command
/// decides here.
pub fn runs_in_extension(command: &Command) -> bool {
    match command {
        Command::OnOutput { command, .. } => runs_in_extension(command),
        Command::SavePreset(_) | Command::ApplyPreset(_) => true,
        // Deleting a preset frees data the user already has.
        Command::DeletePreset(_)
        | Command::AddWindow(_)
        | Command::RemoveWindow(_)
        | Command::SetActiveWindow(_)
        | Command::SelectLayout(_)
        | Command::ToggleLayout(_)
        | Command::CycleLayout { .. }
        | Command::SwapFocused { .. }
        | Command::Focus(_)
        | Command::Swap(_)
        | Command::FocusMain
        | Command::SwapMain
        | Command::FocusScreen(_)
        | Command::ThrowScreen(_)
        | Command::ThrowWorkspace(_)
        | Command::ToggleFocusFollowsMouse
        | Command::ToggleNewWindowsToMain
        | Command::Relaunch
        | Command::ReevaluateWindows
        | Command::ShowShortcuts
        | Command::RestoreWindowPositions
        | Command::DisplayLayoutHud
        | Command::CustomLayoutCommand(_)
        | Command::SwapWindows { .. }
        | Command::SetMainPaneRatio(_)
        | Command::ShrinkMain
        | Command::ExpandMain
        | Command::IncreaseMainPaneCount
        | Command::DecreaseMainPaneCount
        | Command::ToggleFloat
        | Command::ToggleSticky
        | Command::MoveWindowToOutput { .. }
        | Command::FocusWindow(_)
        | Command::SetWindowFloating { .. }
        | Command::SetWindowSticky { .. }
        | Command::MoveWindowToWorkspace { .. }
        | Command::SelectScope(_)
        | Command::SelectArrangement(_)
        | Command::SelectWorkspace(_)
        | Command::SetLayoutMemory(_)
        | Command::SetWorkspaceLayout { .. }
        | Command::SetWorkspaceOutputLayout { .. }
        | Command::RestoreSlotOptions { .. }
        | Command::RestoreSlot { .. }
        | Command::ToggleTiling
        | Command::EnableTiling
        | Command::DisableTiling
        | Command::IncreaseWindowMaxCount
        | Command::DecreaseWindowMaxCount
        | Command::ToggleZoomFocused
        | Command::AssignScratchpad
        | Command::ToggleScratchpad
        | Command::FocusCardinal(_)
        | Command::SwapCardinal(_)
        | Command::FocusPreviousWindow
        | Command::SelectPreviousWorkspace
        | Command::TogglePresentationMode
        | Command::EqualizeSplits
        | Command::FlipBspSplit
        | Command::SetMainPaneCount(_)
        | Command::FocusMruBack
        | Command::FocusNextSameApp { .. }
        | Command::SaveFocusedWindowRule => false,
    }
}

/// Applies `preset` to the active workspace/output, as [`apply_command`] applies
/// a command.
///
/// On [`Err`] the state is unchanged.
pub fn apply_layout_preset(
    state: &mut Session,
    preset: &crate::model::LayoutPreset,
) -> Result<Vec<Effect>, CoreError> {
    let mut candidate = state.clone();
    let effects = apply_preset(&mut candidate, preset)?;
    *state = candidate;
    Ok(effects)
}

/// The physical monitor survives even when all monitors share one layout slot.
#[derive(Clone, Copy)]
struct CommandTarget {
    output: Option<OutputId>,
}

impl CommandTarget {
    fn resolve(state: &Session, explicit: Option<OutputId>) -> Result<Self, CoreError> {
        if let Some(output) = explicit
            && state.output(output).is_none()
        {
            return Err(CoreError::UnknownOutput(output));
        }
        Ok(Self {
            output: explicit.or_else(|| state.command_output()),
        })
    }

    fn excluded(self, state: &Session) -> Option<Vec<Effect>> {
        self.output
            .and_then(|output| leave_if_excluded(state, output))
    }
}

fn reduce(state: &mut Session, command: Command) -> Result<Vec<Effect>, CoreError> {
    let (explicit, command) = match command {
        Command::OnOutput { output, command } => (Some(output), *command),
        other => (None, other),
    };
    let layout_command = matches!(
        command,
        Command::SelectLayout(_)
            | Command::ToggleLayout(_)
            | Command::CycleLayout { .. }
            | Command::SetMainPaneRatio(_)
            | Command::SetMainPaneCount(_)
            | Command::ExpandMain
            | Command::ShrinkMain
            | Command::IncreaseMainPaneCount
            | Command::DecreaseMainPaneCount
            | Command::CustomLayoutCommand(_)
            | Command::EqualizeSplits
            | Command::FlipBspSplit
    );
    if explicit.is_some() && !layout_command {
        return Err(CoreError::Unhandled);
    }
    // A BSP split belongs to the focused window even when the pointer has moved.
    let explicit = if matches!(command, Command::FlipBspSplit) {
        explicit.or_else(|| state.focused_output())
    } else {
        explicit
    };
    let target = CommandTarget::resolve(state, explicit)?;
    if layout_command && let Some(effects) = target.excluded(state) {
        return Ok(effects);
    }
    match command {
        Command::AddWindow(window) => add_window(state, *window),
        Command::RemoveWindow(window) => remove_window(state, window),
        Command::SetActiveWindow(window) => set_active_window(state, window),
        Command::SelectLayout(layout) => {
            // Setting a layout neither toggles back nor records a previous one.
            let target = switch_layout(state, layout, target.output)?;
            target_effects(state, target, true)
        }
        Command::ToggleLayout(layout) => {
            let target = toggle_layout(state, layout, target.output)?;
            target_effects(state, target, true)
        }
        Command::CycleLayout { forward } => cycle_layout(state, forward, target.output),
        Command::OnOutput { .. } => Err(CoreError::Unhandled),
        Command::SwapFocused { direction } => swap_focused(state, direction),
        Command::Focus(direction) => focus_circular(state, direction),
        Command::Swap(direction) => swap_circular(state, direction),
        Command::FocusMain => focus_main(state),
        Command::SwapMain => swap_main(state),
        Command::FocusScreen(target) => focus_screen(state, target),
        Command::ThrowScreen(target) => throw_screen(state, target),
        Command::ThrowWorkspace(target) => throw_workspace(state, target),
        Command::ToggleFocusFollowsMouse => toggle_focus_follows_mouse(state),
        Command::ToggleNewWindowsToMain => toggle_new_windows_to_main(state),
        Command::Relaunch => Ok(vec![Effect::Relaunch]),
        Command::ReevaluateWindows => Ok(vec![Effect::ReevaluateWindows]),
        Command::ShowShortcuts => Ok(vec![Effect::ShowShortcuts]),
        Command::DisplayLayoutHud => Ok(hud_request(
            state.policy.layout_hud && !state.layout_hud_silenced(),
            Effect::ShowLayoutHud,
        )),
        Command::CustomLayoutCommand(command) => custom_layout_command(state, command, target),
        Command::SwapWindows { left, right } => swap_windows(state, left, right),
        Command::SetMainPaneRatio(ratio) => set_main_pane_ratio(state, ratio, target.output),
        Command::ShrinkMain => resize_main(state, false, target),
        Command::ExpandMain => resize_main(state, true, target),
        Command::IncreaseMainPaneCount => main_pane_count(state, true, target),
        Command::DecreaseMainPaneCount => main_pane_count(state, false, target),
        Command::ToggleFloat => toggle_float(state),
        Command::ToggleSticky => toggle_sticky(state),
        Command::MoveWindowToOutput { window, output } => {
            move_window_to_output(state, window, output)
        }
        Command::FocusWindow(window) => focus_window(state, window),
        Command::SetWindowFloating { window, floating } => {
            set_window_floating(state, window, floating)
        }
        Command::SetWindowSticky { window, sticky } => set_window_sticky(state, window, sticky),
        Command::MoveWindowToWorkspace { window, workspace } => {
            move_window_to_workspace(state, window, workspace)
        }
        Command::SelectScope(scope) => select_scope(state, scope),
        Command::SelectArrangement(mode) => select_arrangement(state, mode),
        Command::SelectWorkspace(workspace) => select_workspace(state, workspace),
        Command::SetLayoutMemory(memory) => set_layout_memory(state, memory),
        Command::SetWorkspaceLayout { workspace, layout } => {
            set_workspace_layout(state, workspace, layout)
        }
        Command::SetWorkspaceOutputLayout {
            workspace,
            output,
            layout,
        } => set_workspace_output_layout(state, workspace, output, layout),
        Command::RestoreSlotOptions {
            workspace,
            output,
            options,
        } => restore_slot_options(state, LayoutSlot { workspace, output }, options),
        Command::RestoreSlot {
            workspace,
            output,
            entry,
        } => restore_slot(state, LayoutSlot { workspace, output }, entry),
        Command::ToggleTiling => set_tiling(state, None),
        Command::EnableTiling => set_tiling(state, Some(true)),
        Command::DisableTiling => set_tiling(state, Some(false)),
        Command::RestoreWindowPositions => {
            let mut effects = set_tiling(state, Some(false))?;
            effects.push(Effect::RestoreWindowPositions);
            Ok(effects)
        }
        Command::IncreaseWindowMaxCount => change_window_max_count(state, true),
        Command::DecreaseWindowMaxCount => change_window_max_count(state, false),
        Command::ToggleZoomFocused => toggle_zoom_focused(state),
        Command::AssignScratchpad => assign_scratchpad(state),
        Command::ToggleScratchpad => toggle_scratchpad(state),
        Command::FocusCardinal(direction) => focus_cardinal(state, direction),
        Command::SwapCardinal(direction) => swap_cardinal(state, direction),
        Command::FocusPreviousWindow => focus_previous_window(state),
        Command::SelectPreviousWorkspace => select_previous_workspace(state),
        Command::TogglePresentationMode => toggle_presentation_mode(state),
        // Named presets belong to an extension ([`runs_in_extension`]): the core only
        // captures and applies one.
        Command::SavePreset(_) | Command::ApplyPreset(_) => Err(CoreError::Unhandled),
        Command::DeletePreset(name) => delete_preset(state, &name),
        Command::EqualizeSplits => equalize_splits(state, target),
        Command::FlipBspSplit => flip_bsp_split(state, target),
        Command::SetMainPaneCount(count) => set_main_pane_count(state, count, target.output),
        Command::FocusMruBack => focus_mru_back(state),
        Command::FocusNextSameApp { forward } => focus_next_same_app(state, forward),
        Command::SaveFocusedWindowRule => save_focused_window_rule(state),
    }
}

#[cfg(test)]
mod tests;
