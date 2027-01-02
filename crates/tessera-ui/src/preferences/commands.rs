// SPDX-License-Identifier: GPL-3.0-or-later
//! The command vocabulary the Shortcuts section shows, named by catalog id.

use tessera_core::actions::{IndexedFamily, canonical_id, ids, indexed_family};
use tessera_i18n::Localizer;

/// Commands that carry a configurable keyboard shortcut.
///
/// The interface does not declare an action vocabulary of its own: the core
/// owns the action table, and this type names the subset of it the
/// preferences window exposes. Every name carries the canonical id of the
/// action it stands for, so a row can never disagree with the command the
/// grab fires.
///
/// The catalog message id method lives in [`ShortcutActionExt`], in the
/// presentation crate, because `tessera-core` must not depend on `tessera-i18n`.
pub use tessera_core::actions::ConfigurableAction as ShortcutAction;

/// Presentation-tier extension for [`ShortcutAction`].
pub trait ShortcutActionExt {
    /// The catalog id with the localized command name.
    fn message_id(&self) -> tessera_i18n::Message;
}

impl ShortcutActionExt for ShortcutAction {
    fn message_id(&self) -> tessera_i18n::Message {
        command_message_id(self.action_id())
            .expect("every configurable action must be named by the command catalog")
    }
}
/// Catalog ids for all non-parameterized commands.
///
/// The Shortcuts section renders every one of them through [`command_entries`],
/// so this list is the command reference the preferences window shows, not a
/// parallel manifest.
pub const COMMAND_IDS: &[tessera_i18n::Message] = &[
    tessera_i18n::ids::UI_COMMAND_CYCLE_LAYOUT,
    tessera_i18n::ids::UI_COMMAND_CYCLE_LAYOUT_BACKWARD,
    tessera_i18n::ids::UI_COMMAND_SELECT_TALL_LAYOUT,
    tessera_i18n::ids::UI_COMMAND_SELECT_WIDE_LAYOUT,
    tessera_i18n::ids::UI_COMMAND_SELECT_MAXIMIZED_LAYOUT,
    tessera_i18n::ids::UI_COMMAND_SELECT_COLUMN_LAYOUT,
    tessera_i18n::ids::UI_COMMAND_SHRINK_MAIN,
    tessera_i18n::ids::UI_COMMAND_EXPAND_MAIN,
    tessera_i18n::ids::UI_COMMAND_INCREASE_MAIN,
    tessera_i18n::ids::UI_COMMAND_DECREASE_MAIN,
    tessera_i18n::ids::UI_COMMAND_INCREASE_WINDOW_MAX_COUNT,
    tessera_i18n::ids::UI_COMMAND_DECREASE_WINDOW_MAX_COUNT,
    tessera_i18n::ids::UI_COMMAND_FOCUS_CCW,
    tessera_i18n::ids::UI_COMMAND_FOCUS_CW,
    tessera_i18n::ids::UI_COMMAND_FOCUS_LEFT,
    tessera_i18n::ids::UI_COMMAND_FOCUS_RIGHT,
    tessera_i18n::ids::UI_COMMAND_FOCUS_UP,
    tessera_i18n::ids::UI_COMMAND_FOCUS_DOWN,
    tessera_i18n::ids::UI_COMMAND_FOCUS_MAIN,
    tessera_i18n::ids::UI_COMMAND_FOCUS_PREVIOUS_WINDOW,
    tessera_i18n::ids::UI_COMMAND_FOCUS_SCREEN_CCW,
    tessera_i18n::ids::UI_COMMAND_FOCUS_SCREEN_CW,
    tessera_i18n::ids::UI_COMMAND_SWAP_SCREEN_CCW,
    tessera_i18n::ids::UI_COMMAND_SWAP_SCREEN_CW,
    tessera_i18n::ids::UI_COMMAND_SWAP_CCW,
    tessera_i18n::ids::UI_COMMAND_SWAP_CW,
    tessera_i18n::ids::UI_COMMAND_SWAP_LEFT,
    tessera_i18n::ids::UI_COMMAND_SWAP_RIGHT,
    tessera_i18n::ids::UI_COMMAND_SWAP_UP,
    tessera_i18n::ids::UI_COMMAND_SWAP_DOWN,
    tessera_i18n::ids::UI_COMMAND_SWAP_MAIN,
    tessera_i18n::ids::UI_COMMAND_REEVALUATE_WINDOWS,
    tessera_i18n::ids::UI_COMMAND_SHOW_SHORTCUTS,
    tessera_i18n::ids::UI_COMMAND_RESTORE_WINDOW_POSITIONS,
    tessera_i18n::ids::UI_COMMAND_THROW_SPACE_LEFT,
    tessera_i18n::ids::UI_COMMAND_THROW_SPACE_RIGHT,
    tessera_i18n::ids::UI_COMMAND_SELECT_PREVIOUS_WORKSPACE,
    tessera_i18n::ids::UI_COMMAND_TOGGLE_FLOAT,
    tessera_i18n::ids::UI_COMMAND_TOGGLE_STICKY,
    tessera_i18n::ids::UI_COMMAND_TOGGLE_ZOOM_FOCUSED,
    tessera_i18n::ids::UI_COMMAND_ASSIGN_SCRATCHPAD,
    tessera_i18n::ids::UI_COMMAND_TOGGLE_SCRATCHPAD,
    tessera_i18n::ids::UI_COMMAND_DISPLAY_CURRENT_LAYOUT,
    tessera_i18n::ids::UI_COMMAND_TOGGLE_FOCUS_FOLLOWS_MOUSE,
    tessera_i18n::ids::UI_COMMAND_TOGGLE_TILING,
    tessera_i18n::ids::UI_COMMAND_ENABLE_TILING,
    tessera_i18n::ids::UI_COMMAND_DISABLE_TILING,
    tessera_i18n::ids::UI_COMMAND_TOGGLE_PRESENTATION_MODE,
    tessera_i18n::ids::UI_COMMAND_EQUALIZE_SPLITS,
    tessera_i18n::ids::UI_COMMAND_FLIP_BSP_SPLIT,
    tessera_i18n::ids::UI_COMMAND_FOCUS_MRU_BACK,
    tessera_i18n::ids::UI_COMMAND_FOCUS_NEXT_SAME_APP,
    tessera_i18n::ids::UI_COMMAND_FOCUS_PREV_SAME_APP,
    tessera_i18n::ids::UI_COMMAND_SAVE_FOCUSED_WINDOW_RULE,
    tessera_i18n::ids::UI_COMMAND_RELAUNCH,
];

/// Catalog ids of the commands that carry a placeable, so they are rendered
/// with their arguments instead of in the command reference.
///
/// With [`COMMAND_IDS`] they are the whole command vocabulary; the manifest
/// test checks both against the catalog, so a command cannot lose its
/// translation unnoticed.
pub const PARAMETERIZED_COMMAND_IDS: &[tessera_i18n::Message] = &[
    tessera_i18n::ids::UI_COMMAND_CUSTOM,
    tessera_i18n::ids::UI_COMMAND_THROW_SPACE,
    tessera_i18n::ids::UI_COMMAND_FOCUS_SCREEN,
    tessera_i18n::ids::UI_COMMAND_THROW_SCREEN,
    tessera_i18n::ids::UI_COMMAND_SELECT_LAYOUT,
];

/// Resolves a command or action id to its catalog message id.
///
/// The canonical ids come from [`ids`]: `tessera-core` owns that vocabulary
/// but never prose, so the catalog names live here, in the presentation
/// crate. The numbered families (`focus-screen-<n>`, `throw-screen-<n>`,
/// `swap-screen-<n>`, `throw-space-<n>`) and the layout selection family
/// (`select-<layout>-layout`) resolve by prefix, and the historical spellings
/// resolve to the name of the id they stand for. Returns `None` for ids
/// without a catalog name.
pub fn command_message_id(action_id: &str) -> Option<tessera_i18n::Message> {
    Some(match canonical_id(action_id) {
        ids::CYCLE_LAYOUT | "cycle-layout-forward" => tessera_i18n::ids::UI_COMMAND_CYCLE_LAYOUT,
        ids::CYCLE_LAYOUT_BACKWARD => tessera_i18n::ids::UI_COMMAND_CYCLE_LAYOUT_BACKWARD,
        ids::SELECT_TALL_LAYOUT => tessera_i18n::ids::UI_COMMAND_SELECT_TALL_LAYOUT,
        ids::SELECT_WIDE_LAYOUT => tessera_i18n::ids::UI_COMMAND_SELECT_WIDE_LAYOUT,
        ids::SELECT_MAXIMIZED_LAYOUT => tessera_i18n::ids::UI_COMMAND_SELECT_MAXIMIZED_LAYOUT,
        ids::SELECT_COLUMN_LAYOUT => tessera_i18n::ids::UI_COMMAND_SELECT_COLUMN_LAYOUT,
        ids::SHRINK_MAIN => tessera_i18n::ids::UI_COMMAND_SHRINK_MAIN,
        ids::EXPAND_MAIN => tessera_i18n::ids::UI_COMMAND_EXPAND_MAIN,
        ids::INCREASE_MAIN => tessera_i18n::ids::UI_COMMAND_INCREASE_MAIN,
        ids::DECREASE_MAIN => tessera_i18n::ids::UI_COMMAND_DECREASE_MAIN,
        ids::FOCUS_CW => tessera_i18n::ids::UI_COMMAND_FOCUS_CW,
        ids::FOCUS_CCW => tessera_i18n::ids::UI_COMMAND_FOCUS_CCW,
        ids::FOCUS_LEFT => tessera_i18n::ids::UI_COMMAND_FOCUS_LEFT,
        ids::FOCUS_RIGHT => tessera_i18n::ids::UI_COMMAND_FOCUS_RIGHT,
        ids::FOCUS_UP => tessera_i18n::ids::UI_COMMAND_FOCUS_UP,
        ids::FOCUS_DOWN => tessera_i18n::ids::UI_COMMAND_FOCUS_DOWN,
        ids::SWAP_CW | "swap-focused" => tessera_i18n::ids::UI_COMMAND_SWAP_CW,
        ids::SWAP_CCW => tessera_i18n::ids::UI_COMMAND_SWAP_CCW,
        ids::SWAP_LEFT => tessera_i18n::ids::UI_COMMAND_SWAP_LEFT,
        ids::SWAP_RIGHT => tessera_i18n::ids::UI_COMMAND_SWAP_RIGHT,
        ids::SWAP_UP => tessera_i18n::ids::UI_COMMAND_SWAP_UP,
        ids::SWAP_DOWN => tessera_i18n::ids::UI_COMMAND_SWAP_DOWN,
        ids::FOCUS_MAIN => tessera_i18n::ids::UI_COMMAND_FOCUS_MAIN,
        ids::FOCUS_PREVIOUS_WINDOW => tessera_i18n::ids::UI_COMMAND_FOCUS_PREVIOUS_WINDOW,
        ids::SWAP_MAIN => tessera_i18n::ids::UI_COMMAND_SWAP_MAIN,
        ids::FOCUS_SCREEN_CW => tessera_i18n::ids::UI_COMMAND_FOCUS_SCREEN_CW,
        ids::FOCUS_SCREEN_CCW => tessera_i18n::ids::UI_COMMAND_FOCUS_SCREEN_CCW,
        ids::SWAP_SCREEN_CW => tessera_i18n::ids::UI_COMMAND_SWAP_SCREEN_CW,
        ids::SWAP_SCREEN_CCW => tessera_i18n::ids::UI_COMMAND_SWAP_SCREEN_CCW,
        ids::THROW_SPACE_LEFT => tessera_i18n::ids::UI_COMMAND_THROW_SPACE_LEFT,
        ids::THROW_SPACE_RIGHT => tessera_i18n::ids::UI_COMMAND_THROW_SPACE_RIGHT,
        ids::SELECT_PREVIOUS_WORKSPACE => tessera_i18n::ids::UI_COMMAND_SELECT_PREVIOUS_WORKSPACE,
        ids::TOGGLE_FLOAT | "float-window" => tessera_i18n::ids::UI_COMMAND_TOGGLE_FLOAT,
        ids::TOGGLE_STICKY => tessera_i18n::ids::UI_COMMAND_TOGGLE_STICKY,
        ids::TOGGLE_ZOOM_FOCUSED => tessera_i18n::ids::UI_COMMAND_TOGGLE_ZOOM_FOCUSED,
        ids::ASSIGN_SCRATCHPAD => tessera_i18n::ids::UI_COMMAND_ASSIGN_SCRATCHPAD,
        ids::TOGGLE_SCRATCHPAD => tessera_i18n::ids::UI_COMMAND_TOGGLE_SCRATCHPAD,
        ids::TOGGLE_TILING | "tile-window" => tessera_i18n::ids::UI_COMMAND_TOGGLE_TILING,
        ids::ENABLE_TILING => tessera_i18n::ids::UI_COMMAND_ENABLE_TILING,
        ids::DISABLE_TILING => tessera_i18n::ids::UI_COMMAND_DISABLE_TILING,
        ids::TOGGLE_PRESENTATION_MODE => tessera_i18n::ids::UI_COMMAND_TOGGLE_PRESENTATION_MODE,
        ids::EQUALIZE_SPLITS => tessera_i18n::ids::UI_COMMAND_EQUALIZE_SPLITS,
        ids::FLIP_BSP_SPLIT => tessera_i18n::ids::UI_COMMAND_FLIP_BSP_SPLIT,
        ids::FOCUS_MRU_BACK => tessera_i18n::ids::UI_COMMAND_FOCUS_MRU_BACK,
        ids::FOCUS_NEXT_SAME_APP => tessera_i18n::ids::UI_COMMAND_FOCUS_NEXT_SAME_APP,
        ids::FOCUS_PREV_SAME_APP => tessera_i18n::ids::UI_COMMAND_FOCUS_PREV_SAME_APP,
        ids::SAVE_FOCUSED_WINDOW_RULE => tessera_i18n::ids::UI_COMMAND_SAVE_FOCUSED_WINDOW_RULE,
        ids::REEVALUATE_WINDOWS => tessera_i18n::ids::UI_COMMAND_REEVALUATE_WINDOWS,
        ids::SHOW_SHORTCUTS => tessera_i18n::ids::UI_COMMAND_SHOW_SHORTCUTS,
        ids::RESTORE_WINDOW_POSITIONS => tessera_i18n::ids::UI_COMMAND_RESTORE_WINDOW_POSITIONS,
        ids::DISPLAY_CURRENT_LAYOUT => tessera_i18n::ids::UI_COMMAND_DISPLAY_CURRENT_LAYOUT,
        ids::TOGGLE_FOCUS_FOLLOWS_MOUSE => tessera_i18n::ids::UI_COMMAND_TOGGLE_FOCUS_FOLLOWS_MOUSE,
        ids::TOGGLE_NEW_WINDOWS_TO_MAIN => tessera_i18n::ids::UI_LABEL_NEW_WINDOWS_TO_MAIN,
        ids::RELAUNCH_CONTROLLER => tessera_i18n::ids::UI_COMMAND_RELAUNCH,
        ids::INCREASE_WINDOW_MAX_COUNT => tessera_i18n::ids::UI_COMMAND_INCREASE_WINDOW_MAX_COUNT,
        ids::DECREASE_WINDOW_MAX_COUNT => tessera_i18n::ids::UI_COMMAND_DECREASE_WINDOW_MAX_COUNT,
        "custom" => tessera_i18n::ids::UI_COMMAND_CUSTOM,
        other
            if other
                .parse::<tessera_core::actions::CustomCommand>()
                .is_ok() =>
        {
            tessera_i18n::ids::UI_COMMAND_CUSTOM
        }
        ids::SCOPE_ALL_OUTPUTS => tessera_i18n::ids::UI_ACTION_SCOPE_ALL_OUTPUTS,
        ids::SCOPE_FOCUSED_OUTPUT | ids::SCOPE_FOCUSED_SCREEN => {
            tessera_i18n::ids::UI_ACTION_SCOPE_OUTPUT
        }
        ids::ARRANGEMENT_SHARED => tessera_i18n::ids::UI_ACTION_ARRANGEMENT_SHARED,
        ids::ARRANGEMENT_INDEPENDENT_PER_OUTPUT => {
            tessera_i18n::ids::UI_ACTION_ARRANGEMENT_INDEPENDENT
        }
        "throw-space" => tessera_i18n::ids::UI_COMMAND_THROW_SPACE,
        "focus-screen" => tessera_i18n::ids::UI_COMMAND_FOCUS_SCREEN,
        "throw-screen" => tessera_i18n::ids::UI_COMMAND_THROW_SCREEN,
        "select-layout" => tessera_i18n::ids::UI_COMMAND_SELECT_LAYOUT,
        other => match indexed_family(other) {
            Some(IndexedFamily::FocusScreen) => tessera_i18n::ids::UI_COMMAND_FOCUS_SCREEN,
            Some(IndexedFamily::ThrowScreen | IndexedFamily::SwapScreen) => {
                tessera_i18n::ids::UI_COMMAND_THROW_SCREEN
            }
            Some(IndexedFamily::ThrowSpace) => tessera_i18n::ids::UI_COMMAND_THROW_SPACE,
            None if other.starts_with(ids::SELECT_LAYOUT_PREFIX)
                && other.ends_with(ids::SELECT_LAYOUT_SUFFIX) =>
            {
                tessera_i18n::ids::UI_COMMAND_SELECT_LAYOUT
            }
            None => return None,
        },
    })
}

/// The command `id` named in the active language. The numbered families and the
/// custom layout commands carry their number, a layout selection its layout; an
/// id without a catalog name stays as it is.
pub fn command_label(id: &str, localizer: &Localizer) -> String {
    let Some(message_id) = command_message_id(id) else {
        return id.to_owned();
    };
    let mut args = tessera_i18n::FluentArgs::new();
    if let Some((_, number)) = tessera_core::actions::parse_indexed(id) {
        args.set("number", number);
    } else if let Some(number) = id
        .parse::<tessera_core::actions::CustomCommand>()
        .ok()
        .and_then(|_| id.strip_prefix("command")?.parse::<u32>().ok())
    {
        args.set("number", number);
    } else if let Some(layout) = tessera_core::actions::layout_selection_layout(id) {
        args.set("layout", super::layout_label(layout, localizer));
    } else {
        return message_id.text(localizer);
    }
    localizer.text_with(message_id.as_str(), &args)
}

/// One command in the reference list of the Shortcuts section.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandEntry {
    /// Catalog id that names the command.
    pub message_id: tessera_i18n::Message,
    /// Localized command name in the active language.
    pub label: String,
}

/// Every command Tessera dispatches that takes no argument, named in the
/// active language.
///
/// The preferences window renders this list after the editable shortcut rows,
/// so the whole command vocabulary reached by [`COMMAND_IDS`] is visible
/// instead of living only in the catalog. Parameterized families
/// (`throw-space-<n>`, `select-<layout>-layout`,...) are resolved by
/// [`command_message_id`] and rendered with their arguments where they are
/// dispatched.
pub fn command_entries(localizer: &Localizer) -> Vec<CommandEntry> {
    COMMAND_IDS
        .iter()
        .map(|&message_id| CommandEntry {
            message_id,
            label: message_id.text(localizer),
        })
        .collect()
}

/// Every `ui-*` and `error-ui-*` id in the catalog, derived from the catalog
/// itself: the window's own text and the validation errors it shows.
///
/// The window renders some ids directly and reaches the rest through the
/// shared tables (`LAYOUT_ENTRIES`, `ShortcutAction`, `NumericField`,
/// `COMMAND_IDS`). Deriving the manifest from the catalog is what keeps those
/// views from drifting: a hand-written concatenation silently omitted ids the
/// crate renders, such as `ui-action-scope-output-named` and the whole
/// `ui-tray-*` family. The manifest test checks every code-owned table is
/// inside this derived set.
pub fn message_ids() -> Vec<&'static str> {
    let mut ids = tessera_i18n::manifest::catalog_ids_with_prefix("ui-");
    ids.extend(tessera_i18n::manifest::catalog_ids_with_prefix("error-ui-"));
    ids
}
