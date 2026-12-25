// SPDX-License-Identifier: GPL-3.0-or-later
//! Single source of truth for parameterless application actions.
//!
//! Every surface that names an action (the keyboard grab table, the GAction
//! bridge, the preferences shortcut rows, and the tray) resolves its id here.
//! Each row binds the stable action id to its core [`Command`] and its default
//! chord in configuration notation, and names the shortcut action it triggers.
//! This crate stays protocol-neutral: the chord is a configuration string,
//! never localized prose.

use crate::Command;
use crate::commands::{ScreenTarget, WorkspaceTarget};
use crate::{ArrangementMode, OutputId, TilingScope};

/// Prefix of dynamic custom-layout action ids: `select-custom-<key>`.
pub const CUSTOM_LAYOUT_ACTION_PREFIX: &str = "select-custom-";

/// Highest 1-based screen index of the numbered screen actions
/// (`focus/throw/swap-screen-1...5`); action ids, configuration keys and the
/// shortcut parser all share this one limit.
pub const MAX_SCREEN_ACTION: u32 = 5;

/// Highest 1-based space index exposed as a numbered action
/// (`throw-space-1...16`).
pub const MAX_SPACE_ACTION: u32 = 16;

/// Runtime action resolver signature.
pub type RuntimeActionResolver = fn(Option<OutputId>) -> Option<Command>;

/// Single source of truth for runtime actions and their command resolvers.
///
/// They are deliberately outside [`action_ids`]: that list is the chord
/// table, and these ids either need the focused output to become a
/// [`Command`] (`scope-focused-*`) or have no default chord. Both
/// [`RUNTIME_ACTION_IDS`] and the runtime resolver in [`action_command_for`]
/// derive from this table so they cannot drift.
pub const RUNTIME_DEFINITIONS: &[(&str, RuntimeActionResolver)] = &[
    (ids::SCOPE_ALL_OUTPUTS, |_| {
        Some(Command::SelectScope(TilingScope::AllOutputs))
    }),
    (ids::SCOPE_FOCUSED_OUTPUT, focused_output_scope),
    (ids::SCOPE_FOCUSED_SCREEN, focused_output_scope),
    (ids::ARRANGEMENT_SHARED, |_| {
        Some(Command::SelectArrangement(ArrangementMode::Shared))
    }),
    (ids::ARRANGEMENT_INDEPENDENT_PER_OUTPUT, |_| {
        Some(Command::SelectArrangement(
            ArrangementMode::IndependentPerOutput,
        ))
    }),
];

fn focused_output_scope(focused_output: Option<OutputId>) -> Option<Command> {
    focused_output.map(|output| Command::SelectScope(TilingScope::Output(output)))
}

const RUNTIME_ID_COUNT: usize = RUNTIME_DEFINITIONS.len();

const RUNTIME_IDS: [&str; RUNTIME_ID_COUNT] = {
    let mut out = [""; RUNTIME_ID_COUNT];
    let mut i = 0;
    while i < RUNTIME_ID_COUNT {
        out[i] = RUNTIME_DEFINITIONS[i].0;
        i += 1;
    }
    out
};

/// Actions that need the live session or name a presentation-only choice.
///
/// Every surface that exposes actions also registers [`RUNTIME_ACTION_IDS`].
pub const RUNTIME_ACTION_IDS: &[&str] = &RUNTIME_IDS;

/// Numbered action families whose id ends in a one-based index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexedFamily {
    /// `focus-screen-N`.
    FocusScreen,
    /// `throw-screen-N`.
    ThrowScreen,
    /// `swap-screen-N` (same command as `throw-screen-N`).
    SwapScreen,
    /// `throw-space-N`.
    ThrowSpace,
}

/// The fixed action table: constant, id, command, default chord, shortcut.
/// Every other spelling of these actions is generated from these rows.
macro_rules! with_fixed_actions {
    ($callback:ident) => {
        $callback! {
            CYCLE_LAYOUT, "cycle-layout", Command::CycleLayout { forward: true }, Some("mod1+space"), ShortcutAction::CycleLayoutForward;
            CYCLE_LAYOUT_BACKWARD, "cycle-layout-backward", Command::CycleLayout { forward: false }, Some("mod2+space"), ShortcutAction::CycleLayoutBackward;
            SHRINK_MAIN, "shrink-main", Command::ShrinkMain, Some("mod1+h"), ShortcutAction::ShrinkMain;
            EXPAND_MAIN, "expand-main", Command::ExpandMain, Some("mod1+l"), ShortcutAction::ExpandMain;
            INCREASE_MAIN, "increase-main", Command::IncreaseMainPaneCount, Some("mod1+,"), ShortcutAction::IncreaseMain;
            DECREASE_MAIN, "decrease-main", Command::DecreaseMainPaneCount, Some("mod1+."), ShortcutAction::DecreaseMain;
            FOCUS_CW, "focus-cw", Command::Focus(Direction::Clockwise), Some("mod1+k"), ShortcutAction::FocusClockwise;
            FOCUS_CCW, "focus-ccw", Command::Focus(Direction::CounterClockwise), Some("mod1+j"), ShortcutAction::FocusCounterClockwise;
            SWAP_CW, "swap-cw", Command::Swap(Direction::Clockwise), Some("mod2+k"), ShortcutAction::SwapClockwise;
            SWAP_CCW, "swap-ccw", Command::Swap(Direction::CounterClockwise), Some("mod2+j"), ShortcutAction::SwapCounterClockwise;
            FOCUS_MAIN, "focus-main", Command::FocusMain, Some("mod1+m"), ShortcutAction::FocusMain;
            SWAP_MAIN, "swap-main", Command::SwapMain, Some("mod1+enter"), ShortcutAction::SwapMain;
            FOCUS_SCREEN_CW, "focus-screen-cw", Command::FocusScreen(ScreenTarget::Next), Some("mod1+n"), ShortcutAction::FocusOutputClockwise;
            FOCUS_SCREEN_CCW, "focus-screen-ccw", Command::FocusScreen(ScreenTarget::Previous), Some("mod1+p"), ShortcutAction::FocusOutputCounterClockwise;
            SWAP_SCREEN_CW, "swap-screen-cw", Command::ThrowScreen(ScreenTarget::Next), Some("mod2+l"), ShortcutAction::SwapOutputClockwise;
            SWAP_SCREEN_CCW, "swap-screen-ccw", Command::ThrowScreen(ScreenTarget::Previous), Some("mod2+h"), ShortcutAction::SwapOutputCounterClockwise;
            THROW_SPACE_LEFT, "throw-space-left", Command::ThrowWorkspace(WorkspaceTarget::Left), Some("mod2+b"), ShortcutAction::ThrowToWorkspacePrevious;
            THROW_SPACE_RIGHT, "throw-space-right", Command::ThrowWorkspace(WorkspaceTarget::Right), Some("mod2+f"), ShortcutAction::ThrowToWorkspaceNext;
            TOGGLE_FLOAT, "toggle-float", Command::ToggleFloat, Some("mod1+t"), ShortcutAction::ToggleFloat;
            TOGGLE_STICKY, "toggle-sticky", Command::ToggleSticky, None, ShortcutAction::ToggleSticky;
            TOGGLE_TILING, "toggle-tiling", Command::ToggleTiling, Some("mod2+t"), ShortcutAction::ToggleTiling;
            ENABLE_TILING, "enable-tiling", Command::EnableTiling, None, ShortcutAction::EnableTiling;
            DISABLE_TILING, "disable-tiling", Command::DisableTiling, None, ShortcutAction::DisableTiling;
            REEVALUATE_WINDOWS, "reevaluate-windows", Command::ReevaluateWindows, Some("mod1+z"), ShortcutAction::ReevaluateWindows;
            SHOW_SHORTCUTS, "show-shortcuts", Command::ShowShortcuts, Some("mod1+/"), ShortcutAction::ShowShortcuts;
            RESTORE_WINDOW_POSITIONS, "restore-window-positions", Command::RestoreWindowPositions, None, ShortcutAction::RestoreWindowPositions;
            DISPLAY_CURRENT_LAYOUT, "display-current-layout", Command::DisplayLayoutHud, Some("mod1+i"), ShortcutAction::DisplayCurrentLayout;
            TOGGLE_FOCUS_FOLLOWS_MOUSE, "toggle-focus-follows-mouse", Command::ToggleFocusFollowsMouse, Some("mod2+x"), ShortcutAction::ToggleFocusFollowsMouse;
            TOGGLE_NEW_WINDOWS_TO_MAIN, "toggle-new-windows-to-main", Command::ToggleNewWindowsToMain, None, ShortcutAction::ToggleNewWindowsToMain;
            RELAUNCH_CONTROLLER, "relaunch-controller", Command::Relaunch, Some("mod2+z"), ShortcutAction::RelaunchController;
            INCREASE_WINDOW_MAX_COUNT, "increase-window-max-count", Command::IncreaseWindowMaxCount, None, ShortcutAction::IncreaseWindowMaxCount;
            DECREASE_WINDOW_MAX_COUNT, "decrease-window-max-count", Command::DecreaseWindowMaxCount, None, ShortcutAction::DecreaseWindowMaxCount;
            TOGGLE_ZOOM_FOCUSED, "toggle-zoom-focused", Command::ToggleZoomFocused, None, ShortcutAction::ToggleZoomFocused;
            ASSIGN_SCRATCHPAD, "assign-scratchpad", Command::AssignScratchpad, None, ShortcutAction::AssignScratchpad;
            TOGGLE_SCRATCHPAD, "toggle-scratchpad", Command::ToggleScratchpad, None, ShortcutAction::ToggleScratchpad;
            FOCUS_LEFT, "focus-left", Command::FocusCardinal(CardinalDirection::Left), None, ShortcutAction::FocusLeft;
            FOCUS_RIGHT, "focus-right", Command::FocusCardinal(CardinalDirection::Right), None, ShortcutAction::FocusRight;
            FOCUS_UP, "focus-up", Command::FocusCardinal(CardinalDirection::Up), None, ShortcutAction::FocusUp;
            FOCUS_DOWN, "focus-down", Command::FocusCardinal(CardinalDirection::Down), None, ShortcutAction::FocusDown;
            SWAP_LEFT, "swap-left", Command::SwapCardinal(CardinalDirection::Left), None, ShortcutAction::SwapLeft;
            SWAP_RIGHT, "swap-right", Command::SwapCardinal(CardinalDirection::Right), None, ShortcutAction::SwapRight;
            SWAP_UP, "swap-up", Command::SwapCardinal(CardinalDirection::Up), None, ShortcutAction::SwapUp;
            SWAP_DOWN, "swap-down", Command::SwapCardinal(CardinalDirection::Down), None, ShortcutAction::SwapDown;
            FOCUS_PREVIOUS_WINDOW, "focus-previous-window", Command::FocusPreviousWindow, None, ShortcutAction::FocusPreviousWindow;
            SELECT_PREVIOUS_WORKSPACE, "select-previous-workspace", Command::SelectPreviousWorkspace, None, ShortcutAction::SelectPreviousWorkspace;
            TOGGLE_PRESENTATION_MODE, "toggle-presentation-mode", Command::TogglePresentationMode, None, ShortcutAction::TogglePresentationMode;
            EQUALIZE_SPLITS, "equalize-splits", Command::EqualizeSplits, None, ShortcutAction::EqualizeSplits;
            FLIP_BSP_SPLIT, "flip-bsp-split", Command::FlipBspSplit, None, ShortcutAction::FlipBspSplit;
            FOCUS_MRU_BACK, "focus-mru-back", Command::FocusMruBack, None, ShortcutAction::FocusMruBack;
            FOCUS_NEXT_SAME_APP, "focus-next-same-app", Command::FocusNextSameApp { forward: true }, None, ShortcutAction::FocusNextSameApp;
            FOCUS_PREV_SAME_APP, "focus-prev-same-app", Command::FocusNextSameApp { forward: false }, None, ShortcutAction::FocusPrevSameApp;
            SAVE_FOCUSED_WINDOW_RULE, "save-focused-window-rule", Command::SaveFocusedWindowRule, None, ShortcutAction::SaveFocusedWindowRule;
        }
    };
}

/// Emits one `ids` constant per row, plus `ALL` in row order.
macro_rules! emit_ids {
    ($($name:ident, $id:literal, $command:expr, $chord:expr, $action:expr;)*) => {
        $(
            #[doc = concat!("`", $id, "`.")]
            pub const $name: &str = $id;
        )*

        /// Every fixed action id, in the order the table declares them.
        pub const ALL: &[&str] = &[$($name),*];
    };
}

/// Emits the table rows as `ActionDefinition` values.
macro_rules! emit_definitions {
    ($($name:ident, $id:literal, $command:expr, $chord:expr, $action:expr;)*) => {
        vec![$(ActionDefinition {
            id: ids::$name,
            command: $command,
            default_chord: $chord,
            action: $action,
        }),*]
    };
}

pub mod chord;
pub mod ids;
pub mod keys;
mod shortcut;
mod table;

pub use shortcut::{
    ConfigurableAction, CustomCommand, MainPaneCommand, ParseCustomCommandError, ShortcutAction,
};
pub use table::{
    ActionDefinition, DefaultChord, LayoutSelectionDefinition, action_definition,
    action_definitions, default_chords, layout_selection_definition_for_id,
    layout_selection_definitions, layout_selection_layout,
};

const INDEXED_PREFIXES: [(&str, IndexedFamily); 4] = [
    ("focus-screen-", IndexedFamily::FocusScreen),
    ("throw-screen-", IndexedFamily::ThrowScreen),
    ("swap-screen-", IndexedFamily::SwapScreen),
    ("throw-space-", IndexedFamily::ThrowSpace),
];

/// Maps the historical `relaunch` spelling onto the canonical table id.
///
/// A surface that names an action resolves the alias first, so a historical
/// spelling never needs an entry of its own.
pub fn canonical_id(id: &str) -> &str {
    if id == "relaunch" {
        ids::RELAUNCH_CONTROLLER
    } else {
        id
    }
}

/// The numbered family an id names, regardless of its index.
///
/// Unlike [`parse_indexed`] it classifies by prefix and accepts any suffix, so
/// a presentation crate can name a family without validating the index.
pub fn indexed_family(id: &str) -> Option<IndexedFamily> {
    INDEXED_PREFIXES
        .iter()
        .find(|(prefix, _)| id.starts_with(prefix))
        .map(|(_, family)| *family)
}

/// Splits a numbered action id into its family and its one-based index.
///
/// Index `0` and non-numeric suffixes yield `None`.
pub fn parse_indexed(id: &str) -> Option<(IndexedFamily, u32)> {
    INDEXED_PREFIXES.iter().find_map(|(prefix, family)| {
        let index = id.strip_prefix(prefix)?.parse::<u32>().ok()?;
        (index >= 1).then_some((*family, index))
    })
}

/// Core command for an action id, with the focused output supplied by the
/// caller.
///
/// `scope-focused-output` and its historical `scope-focused-screen` spelling
/// need the output that owns the focused window; without one they resolve to
/// `None`. Action indices are one-based; reducer indices are zero-based. The
/// `relaunch` spelling is an alias of `relaunch-controller`. Layout selection
/// (`select-<layout>-layout`) toggles to the named layout, and back to the
/// previous one when it is already current.
pub fn action_command_for(id: &str, focused_output: Option<OutputId>) -> Option<Command> {
    let id = canonical_id(id);
    if let Some((_, resolve)) = RUNTIME_DEFINITIONS
        .iter()
        .find(|(runtime_id, _)| *runtime_id == id)
    {
        return resolve(focused_output);
    }
    if let Some(definition) = action_definition(id) {
        return Some(definition.command.clone());
    }
    if let Some(layout) = layout_selection_layout(id) {
        return Some(Command::ToggleLayout(layout));
    }
    if let Some(name) = id.strip_prefix("save-preset-")
        && !name.is_empty()
    {
        return Some(Command::SavePreset(name.to_owned()));
    }
    if let Some(name) = id.strip_prefix("apply-preset-")
        && !name.is_empty()
    {
        return Some(Command::ApplyPreset(name.to_owned()));
    }
    if let Some(name) = id.strip_prefix("delete-preset-")
        && !name.is_empty()
    {
        return Some(Command::DeletePreset(name.to_owned()));
    }
    if let Some(count_str) = id.strip_prefix("set-main-pane-count-")
        && let Ok(count) = count_str.parse::<usize>()
    {
        return Some(Command::SetMainPaneCount(count));
    }
    let (family, index) = parse_indexed(id)?;
    let index = index - 1;
    Some(match family {
        IndexedFamily::FocusScreen => Command::FocusScreen(ScreenTarget::Index(index)),
        IndexedFamily::ThrowSpace => Command::ThrowWorkspace(WorkspaceTarget::Index(index)),
        IndexedFamily::ThrowScreen | IndexedFamily::SwapScreen => {
            Command::ThrowScreen(ScreenTarget::Index(index))
        }
    })
}

/// Core command for an action id that does not depend on the live session.
///
/// Equivalent to [`action_command_for`] with no focused output.
pub fn action_command(id: &str) -> Option<Command> {
    action_command_for(id, None)
}

/// Layout selection keys without a default chord, in layout order.
pub fn unbound_layout_ids() -> impl Iterator<Item = String> {
    crate::layout::LayoutId::ALL
        .into_iter()
        .map(|layout| ShortcutAction::SelectLayout(layout).as_str())
        .filter(|id| layout_selection_definition_for_id(id).is_none())
}

/// The standard action list in display order: the table with the default layout
/// selection family right after the layout cycle, then the numbered screen
/// families for `1..=MAX_SCREEN_ACTION`, then the numbered space family for
/// `1..=MAX_SPACE_ACTION`.
pub fn action_ids() -> Vec<String> {
    let mut ids: Vec<String> = action_definitions()
        .iter()
        .map(|definition| definition.id.to_owned())
        .collect();
    let after_cycle = ids
        .iter()
        .position(|id| id == self::ids::CYCLE_LAYOUT_BACKWARD)
        .map_or(ids.len(), |position| position + 1);
    ids.splice(
        after_cycle..after_cycle,
        layout_selection_definitions()
            .iter()
            .map(|definition| definition.id.to_owned()),
    );
    for index in 1..=MAX_SCREEN_ACTION {
        for (prefix, family) in INDEXED_PREFIXES {
            if family != IndexedFamily::ThrowSpace {
                ids.push(format!("{prefix}{index}"));
            }
        }
    }
    for (prefix, family) in INDEXED_PREFIXES {
        if family == IndexedFamily::ThrowSpace {
            ids.extend((1..=MAX_SPACE_ACTION).map(|index| format!("{prefix}{index}")));
        }
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_family_covers_the_same_range_in_ids_and_shortcuts() {
        let ids = action_ids();
        for (prefix, family) in INDEXED_PREFIXES {
            if family == IndexedFamily::ThrowSpace {
                continue;
            }
            for index in 1..=MAX_SCREEN_ACTION {
                let id = format!("{prefix}{index}");
                assert!(ids.contains(&id), "{id}");
                assert!(ShortcutAction::from_key(&id).is_some(), "{id}");
            }
            let beyond = format!("{prefix}{}", MAX_SCREEN_ACTION + 1);
            assert!(!ids.contains(&beyond), "{beyond}");
            assert_eq!(ShortcutAction::from_key(&beyond), None, "{beyond}");
        }
    }
}
