// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::LazyLock;

use strum::IntoEnumIterator;

use super::ids;
use super::shortcut::{CustomCommand, ShortcutAction};
use crate::Command;
use crate::commands::{CardinalDirection, Direction, ScreenTarget, WorkspaceTarget};
use crate::layout::LayoutId;

/// One application action, shared by every input and presentation surface.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionDefinition {
    /// Stable action id (`cycle-layout`, `focus-cw`,...).
    pub id: &'static str,
    /// Core command the action dispatches.
    pub command: Command,
    /// Default chord in configuration notation (`mod1+space`), or `None` when
    /// the action has no default binding. Each chord is unique across the table.
    pub default_chord: Option<&'static str>,
    /// The action a shortcut triggers for this id.
    pub action: ShortcutAction,
}

/// One shortcut that selects a specific layout.
///
/// The layout selection family (`select-<layout-key>-layout`) is not part of
/// [`action_definitions`]: those actions are not parameterless commands, they
/// name a layout, and `action_command_for` resolves them to
/// [`Command::ToggleLayout`]. The core owns the family because the layout
/// vocabulary ([`LayoutId`]) lives here, so the ids, their commands and their
/// default chords have exactly one home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutSelectionDefinition {
    /// Stable action id (`select-tall-layout`).
    pub id: &'static str,
    /// Layout the shortcut selects.
    pub layout: LayoutId,
    /// Default chord in configuration notation (`mod1+a`).
    pub default_chord: &'static str,
    /// The action a shortcut triggers for this id.
    pub action: ShortcutAction,
}

/// The layout selection shortcuts that ship with a default chord.
///
/// Only the four upstream shortcuts are listed: every other layout stays
/// bindable by the user, but never takes a chord that upstream does not have.
static LAYOUT_SELECTION_DEFINITIONS: &[LayoutSelectionDefinition] = &[
    LayoutSelectionDefinition {
        id: ids::SELECT_TALL_LAYOUT,
        layout: LayoutId::Tall,
        default_chord: "mod1+a",
        action: ShortcutAction::SelectLayout(LayoutId::Tall),
    },
    LayoutSelectionDefinition {
        id: ids::SELECT_WIDE_LAYOUT,
        layout: LayoutId::Wide,
        default_chord: "mod1+s",
        action: ShortcutAction::SelectLayout(LayoutId::Wide),
    },
    LayoutSelectionDefinition {
        id: ids::SELECT_MAXIMIZED_LAYOUT,
        layout: LayoutId::Maximized,
        default_chord: "mod1+d",
        action: ShortcutAction::SelectLayout(LayoutId::Maximized),
    },
    LayoutSelectionDefinition {
        id: ids::SELECT_COLUMN_LAYOUT,
        layout: LayoutId::Column,
        default_chord: "mod1+f",
        action: ShortcutAction::SelectLayout(LayoutId::Column),
    },
];

/// The layout selection shortcuts that ship with a default chord, in table
/// order.
pub fn layout_selection_definitions() -> &'static [LayoutSelectionDefinition] {
    LAYOUT_SELECTION_DEFINITIONS
}

/// The layout selection shortcut for one action id, if the family owns it.
pub fn layout_selection_definition_for_id(id: &str) -> Option<&'static LayoutSelectionDefinition> {
    LAYOUT_SELECTION_DEFINITIONS
        .iter()
        .find(|definition| definition.id == id)
}

/// The layout an action id names, when the id belongs to the selection family.
///
/// The id must spell a layout the core implements; unknown layouts resolve to
/// `None` so a caller never guesses.
pub fn layout_selection_layout(id: &str) -> Option<LayoutId> {
    let key = id
        .strip_prefix(ids::SELECT_LAYOUT_PREFIX)?
        .strip_suffix(ids::SELECT_LAYOUT_SUFFIX)?;
    LayoutId::from_key(key)
}

/// One default chord of an action that ships with one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DefaultChord {
    /// Stable action id the chord binds.
    pub id: &'static str,
    /// Chord in configuration notation (`mod1+space`).
    pub chord: &'static str,
}

/// Every default chord the configuration ships, in one table.
///
/// This is the single source of the default bindings: the parameterless
/// actions of [`action_definitions`] and the layout selection family of
/// [`layout_selection_definitions`]. A crate that needs the default chord of
/// an action reads it here, so a chord cannot be spelled twice with two
/// different values.
///
/// Actions without a default chord are absent: they are bindable, but only by
/// the user.
pub fn default_chords() -> Vec<DefaultChord> {
    let mut chords: Vec<DefaultChord> = action_definitions()
        .iter()
        .filter_map(|definition| {
            definition.default_chord.map(|chord| DefaultChord {
                id: definition.id,
                chord,
            })
        })
        .collect();
    chords.extend(
        LAYOUT_SELECTION_DEFINITIONS
            .iter()
            .map(|definition| DefaultChord {
                id: definition.id,
                chord: definition.default_chord,
            }),
    );
    chords
}

static ACTION_DEFINITIONS: LazyLock<Vec<ActionDefinition>> = LazyLock::new(|| {
    let definition = |id, command, default_chord, action| ActionDefinition {
        id,
        command,
        default_chord,
        action,
    };
    with_fixed_actions!(emit_definitions)
        .into_iter()
        .chain(CustomCommand::iter().map(|command| {
            definition(
                command.into(),
                Command::CustomLayoutCommand(command),
                None,
                ShortcutAction::CustomCommand(command),
            )
        }))
        .collect()
});

/// Every parameterless action, in display order. The slice is the one list
/// that the app dispatch, the GAction bridge and the UI consume.
pub fn action_definitions() -> &'static [ActionDefinition] {
    &ACTION_DEFINITIONS
}

/// The definition for one canonical action id, if the id is parameterless.
pub fn action_definition(id: &str) -> Option<&'static ActionDefinition> {
    ACTION_DEFINITIONS
        .iter()
        .find(|definition| definition.id == id)
}
