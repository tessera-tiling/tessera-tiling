// SPDX-License-Identifier: GPL-3.0-or-later
use std::str::FromStr;

use strum::{AsRefStr, EnumIter, EnumString, IntoEnumIterator, IntoStaticStr};

use super::ids;
use super::{
    IndexedFamily, MAX_SCREEN_ACTION, MAX_SPACE_ACTION, action_definition, action_definitions,
    layout_selection_definition_for_id, layout_selection_definitions, parse_indexed,
};
use crate::layout::LayoutId;

/// An action a shortcut can trigger.
///
/// This is the single action vocabulary of Tessera: the backend re-exports it
/// so an adapter never invents an action of its own, and the interface reads
/// the same type so the rows it edits name the same actions the grabs fire.
///
/// The enum deliberately carries no list of ids. The ids live in the tables
/// below ([`action_definitions`] and [`layout_selection_definitions`]), and
/// each table entry names the action it stands for, so an id and its action
/// cannot drift apart.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ShortcutAction {
    CycleLayoutForward,
    CycleLayoutBackward,
    ShrinkMain,
    ExpandMain,
    IncreaseMain,
    DecreaseMain,
    /// `focus-ccw`.
    FocusCounterClockwise,
    /// `focus-cw`.
    FocusClockwise,
    FocusMain,
    FocusOutputCounterClockwise,
    FocusOutputClockwise,
    /// `focus-screen-N`, 1-based.
    FocusOutput(u8),
    /// `swap-ccw`.
    SwapCounterClockwise,
    /// `swap-cw`.
    SwapClockwise,
    SwapMain,
    SwapOutputCounterClockwise,
    SwapOutputClockwise,
    /// `swap-screen-N` (also `throw-screen-N`), 1-based.
    SwapOutput(u8),
    /// `throw-space-N`, 1-based.
    ThrowToWorkspace(u8),
    ThrowToWorkspacePrevious,
    ThrowToWorkspaceNext,
    ToggleFloat,
    ToggleSticky,
    DisplayCurrentLayout,
    /// `toggle-tiling`.
    ToggleTiling,
    /// `enable-tiling`.
    EnableTiling,
    /// `disable-tiling`.
    DisableTiling,
    /// `reevaluate-windows`.
    ReevaluateWindows,
    OpenSession(u8),
    /// `toggle-focus-follows-mouse`.
    ToggleFocusFollowsMouse,
    /// `toggle-new-windows-to-main`.
    ToggleNewWindowsToMain,
    /// `relaunch-controller`.
    RelaunchController,
    /// `increase-window-max-count`.
    IncreaseWindowMaxCount,
    /// `decrease-window-max-count`.
    DecreaseWindowMaxCount,
    /// `toggle-zoom-focused`.
    ToggleZoomFocused,
    /// `assign-scratchpad`.
    AssignScratchpad,
    /// `toggle-scratchpad`.
    ToggleScratchpad,
    /// `focus-left`.
    FocusLeft,
    /// `focus-right`.
    FocusRight,
    /// `focus-up`.
    FocusUp,
    /// `focus-down`.
    FocusDown,
    /// `swap-left`.
    SwapLeft,
    /// `swap-right`.
    SwapRight,
    /// `swap-up`.
    SwapUp,
    /// `swap-down`.
    SwapDown,
    /// `focus-previous-window`.
    FocusPreviousWindow,
    /// `select-previous-workspace`.
    SelectPreviousWorkspace,
    /// `toggle-presentation-mode`.
    TogglePresentationMode,
    /// `equalize-splits`.
    EqualizeSplits,
    /// `flip-bsp-split`.
    FlipBspSplit,
    /// `focus-mru-back`.
    FocusMruBack,
    /// `focus-next-same-app`.
    FocusNextSameApp,
    /// `focus-prev-same-app`.
    FocusPrevSameApp,
    /// `save-focused-window-rule`.
    SaveFocusedWindowRule,
    /// `select-<layout>-layout` for a layout with a default chord.
    SelectLayout(LayoutId),
    /// `command1`..`command4` (custom layout commands).
    CustomCommand(CustomCommand),
    /// `restore-window-positions`.
    RestoreWindowPositions,
    /// `show-shortcuts`.
    ShowShortcuts,
}

impl ShortcutAction {
    /// The action a command key names.
    ///
    /// The parameterless actions come from the action table, the layout
    /// selection family from the layout selection table, and the numbered
    /// families from the canonical parser, so no id is spelled here.
    pub fn from_key(key: &str) -> Option<Self> {
        if let Some(slot) = key.strip_prefix("open-session-") {
            return slot.parse().ok().map(Self::OpenSession);
        }
        if let Some(definition) = action_definition(key) {
            return Some(definition.action);
        }
        if let Some(definition) = layout_selection_definition_for_id(key) {
            return Some(definition.action);
        }
        let (family, index) = parse_indexed(key)?;
        let index = u8::try_from(index).ok()?;
        match family {
            IndexedFamily::FocusScreen if (1..=MAX_SCREEN_ACTION).contains(&u32::from(index)) => {
                Some(Self::FocusOutput(index))
            }
            IndexedFamily::ThrowScreen | IndexedFamily::SwapScreen
                if (1..=MAX_SCREEN_ACTION).contains(&u32::from(index)) =>
            {
                Some(Self::SwapOutput(index))
            }
            IndexedFamily::ThrowSpace if (1..=MAX_SPACE_ACTION).contains(&u32::from(index)) => {
                Some(Self::ThrowToWorkspace(index))
            }
            _ => None,
        }
    }

    /// The stable identifier of the action.
    ///
    /// For a fixed action this is the id of the table entry that owns it; for a
    /// numbered action it is the id of its family with the index appended.
    pub fn as_str(self) -> String {
        match self {
            Self::OpenSession(index) => format!("open-session-{index}"),
            Self::FocusOutput(index) => format!("focus-screen-{index}"),
            Self::SwapOutput(index) => format!("swap-screen-{index}"),
            Self::ThrowToWorkspace(index) => format!("throw-space-{index}"),
            Self::SelectLayout(layout) => format!(
                "{}{}{}",
                ids::SELECT_LAYOUT_PREFIX,
                layout.key(),
                ids::SELECT_LAYOUT_SUFFIX
            ),
            Self::CustomCommand(command) => command.as_ref().to_owned(),
            other => other
                .fixed_id()
                .expect("every fixed action belongs to a table entry")
                .to_owned(),
        }
    }

    /// The id of the table entry that owns this action, when it has one.
    ///
    /// The numbered families have no fixed id: their id carries the index.
    fn fixed_id(self) -> Option<&'static str> {
        action_definitions()
            .iter()
            .find(|definition| definition.action == self)
            .map(|definition| definition.id)
            .or_else(|| {
                layout_selection_definitions()
                    .iter()
                    .find(|definition| definition.action == self)
                    .map(|definition| definition.id)
            })
    }
}

/// A custom layout command (`command1`..`command4`).
///
/// The one place that spells the ids: the action table, `FromStr` (the
/// boundary that turns a user string into a command) and the
/// `Effect::ForwardToCustomLayout` wire string (the worker receives
/// `command1`..`command4` verbatim) all read this enum.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, EnumIter, AsRefStr, IntoStaticStr)]
pub enum CustomCommand {
    #[strum(serialize = "command1")]
    Command1,
    #[strum(serialize = "command2")]
    Command2,
    #[strum(serialize = "command3")]
    Command3,
    #[strum(serialize = "command4")]
    Command4,
}

/// A string that is not one of `command1`..`command4`.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("unsupported custom layout command {0:?}")]
pub struct ParseCustomCommandError(pub String);

impl FromStr for CustomCommand {
    type Err = ParseCustomCommandError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::iter()
            .find(|command| command.as_ref() == text)
            .ok_or_else(|| ParseCustomCommandError(text.to_owned()))
    }
}

/// A native main-pane command offered to a JavaScript layout.
///
/// The spellings are the reference implementation's `commands` keys, so a
/// custom layout that keeps its own `mainPaneCount` receives the change.
#[derive(
    Clone, Copy, Debug, Eq, Hash, PartialEq, EnumIter, EnumString, AsRefStr, IntoStaticStr,
)]
pub enum MainPaneCommand {
    #[strum(serialize = "expandMain")]
    ExpandMain,
    #[strum(serialize = "shrinkMain")]
    ShrinkMain,
    #[strum(serialize = "increaseMain")]
    IncreaseMain,
    #[strum(serialize = "decreaseMain")]
    DecreaseMain,
}

/// An action the interface lets the user bind a key to.
///
/// The interface does not own an action vocabulary of its own: it names the
/// subset of the core's actions it exposes, and every name here carries the
/// canonical id of the action it stands for. A row in the preferences window
/// therefore cannot disagree with the command the grab fires.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ConfigurableAction {
    /// `cycle-layout`.
    CycleLayoutForward,
    /// `cycle-layout-backward`.
    CycleLayoutBackward,
    /// `toggle-tiling`.
    ///
    /// The historical name of the action, kept because the interface and the
    /// shortcuts it writes have always used it.
    TileFocused,
    /// `toggle-float`.
    FloatFocused,
    /// `focus-main`.
    FocusMain,
    /// `swap-cw`.
    SwapFocused,
}

impl ConfigurableAction {
    /// Every action the interface exposes, in display order.
    pub const ALL: [Self; 6] = [
        Self::CycleLayoutForward,
        Self::CycleLayoutBackward,
        Self::TileFocused,
        Self::FloatFocused,
        Self::FocusMain,
        Self::SwapFocused,
    ];

    /// The canonical id of the action, shared with the core's action table and
    /// the configuration key of the bound command.
    pub fn action_id(self) -> &'static str {
        match self {
            Self::CycleLayoutForward => ids::CYCLE_LAYOUT,
            Self::CycleLayoutBackward => ids::CYCLE_LAYOUT_BACKWARD,
            Self::TileFocused => ids::TOGGLE_TILING,
            Self::FloatFocused => ids::TOGGLE_FLOAT,
            Self::FocusMain => ids::FOCUS_MAIN,
            Self::SwapFocused => ids::SWAP_CW,
        }
    }
}
