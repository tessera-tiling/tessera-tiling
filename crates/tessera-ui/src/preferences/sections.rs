// SPDX-License-Identifier: GPL-3.0-or-later
//! The promises each preferences section makes, as plain data.
//!
//! Every adjustment in the window answers one of three questions: is it
//! written to the configuration file, does it hold only for the running
//! session, or is it not available yet. The answers live here, in data the
//! tests can read without a display.
//!

use tessera_i18n::{BASE_KEYS, FluentArgs, Localizer};

use super::{PreferencesChange, ShortcutAction};

mod destinations;
mod mouse;
mod shortcuts;

pub use destinations::{
    AdjustmentDestination, SectionSummary, SnapshotState, destination_group_title,
    monitors_group_title, page_description_id, section_header_description,
    section_header_description_id, section_header_title,
};
pub use mouse::{
    MouseControlAvailability, MouseControlDescription, MouseControlGroup, UNREACHABLE_REASON_ID,
    describe_mouse_controls_for,
};
pub use shortcuts::{
    CommandShortcutRow, ShortcutFilter, ShortcutRowDescription, collision_holder, command_ids,
    describe_command_shortcuts, describe_shortcuts, filter_command_shortcuts, filter_shortcuts,
    mark_shortcut_conflicts, shown_collisions,
};

/// What a shortcut acts on; it decides the group of its row, in every window
/// that groups the Shortcuts page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShortcutSubject {
    Layouts,
    Windows,
    Monitors,
    Areas,
    Session,
}

impl ShortcutSubject {
    /// The groups, in the order the page shows them.
    pub const ORDER: [Self; 5] = [
        Self::Layouts,
        Self::Windows,
        Self::Monitors,
        Self::Areas,
        Self::Session,
    ];

    /// The group of `action`.
    pub fn of(action: ShortcutAction) -> Self {
        Self::of_command(action.action_id()).expect("every shortcut action has a group")
    }

    /// The group of a command id, from [`FIXED_SUBJECTS`] and the numbered
    /// families of `tessera_core::actions`, grouped.
    /// `None` for an id the core does not know: a new action id has no group
    /// until it is added to the table.
    pub fn of_command(id: &str) -> Option<Self> {
        use tessera_core::actions::{CustomCommand, IndexedFamily, canonical_id, parse_indexed};
        let id = canonical_id(id);
        if let Some((_, subject)) = FIXED_SUBJECTS.iter().find(|(fixed, _)| *fixed == id) {
            return Some(*subject);
        }
        if tessera_core::actions::layout_selection_layout(id).is_some() {
            return Some(Self::Layouts);
        }
        match parse_indexed(id) {
            Some((IndexedFamily::ThrowSpace, _)) => Some(Self::Areas),
            Some((_, _)) => Some(Self::Monitors),
            None => id.parse::<CustomCommand>().ok().map(|_| Self::Windows),
        }
    }

    /// Fixed command ids and their grouping.
    pub fn fixed_subjects() -> &'static [(&'static str, Self)] {
        FIXED_SUBJECTS
    }

    /// The catalog id of the group's title.
    pub fn title_id(self) -> tessera_i18n::Message {
        match self {
            Self::Layouts => tessera_i18n::ids::UI_SHORTCUTS_GROUP_LAYOUTS,
            Self::Windows => tessera_i18n::ids::UI_SHORTCUTS_GROUP_WINDOWS,
            Self::Monitors => tessera_i18n::ids::UI_SHORTCUTS_GROUP_MONITORS,
            Self::Areas => tessera_i18n::ids::UI_SHORTCUTS_GROUP_AREAS,
            Self::Session => tessera_i18n::ids::UI_SHORTCUTS_GROUP_SESSION,
        }
    }
}

/// The group of every fixed action id of the core table (`tessera_core::actions::ids`).
/// The numbered families and the custom commands are resolved by
/// [`ShortcutSubject::of_command`] through their parsers.
const FIXED_SUBJECTS: &[(&str, ShortcutSubject)] = {
    use ShortcutSubject::{Areas, Layouts, Monitors, Session, Windows};
    use tessera_core::actions::ids;
    &[
        (ids::CYCLE_LAYOUT, Layouts),
        (ids::CYCLE_LAYOUT_BACKWARD, Layouts),
        (ids::SELECT_TALL_LAYOUT, Layouts),
        (ids::SELECT_WIDE_LAYOUT, Layouts),
        (ids::SELECT_MAXIMIZED_LAYOUT, Layouts),
        (ids::SELECT_COLUMN_LAYOUT, Layouts),
        (ids::DISPLAY_CURRENT_LAYOUT, Layouts),
        (ids::SHRINK_MAIN, Layouts),
        (ids::EXPAND_MAIN, Layouts),
        (ids::INCREASE_MAIN, Layouts),
        (ids::DECREASE_MAIN, Layouts),
        (ids::EQUALIZE_SPLITS, Layouts),
        (ids::FLIP_BSP_SPLIT, Layouts),
        (ids::FOCUS_CW, Windows),
        (ids::FOCUS_CCW, Windows),
        (ids::FOCUS_LEFT, Windows),
        (ids::FOCUS_RIGHT, Windows),
        (ids::FOCUS_UP, Windows),
        (ids::FOCUS_DOWN, Windows),
        (ids::FOCUS_MAIN, Windows),
        (ids::FOCUS_PREVIOUS_WINDOW, Windows),
        (ids::FOCUS_MRU_BACK, Windows),
        (ids::FOCUS_NEXT_SAME_APP, Windows),
        (ids::FOCUS_PREV_SAME_APP, Windows),
        (ids::SAVE_FOCUSED_WINDOW_RULE, Windows),
        (ids::SWAP_CW, Windows),
        (ids::SWAP_CCW, Windows),
        (ids::SWAP_LEFT, Windows),
        (ids::SWAP_RIGHT, Windows),
        (ids::SWAP_UP, Windows),
        (ids::SWAP_DOWN, Windows),
        (ids::SWAP_MAIN, Windows),
        (ids::TOGGLE_FLOAT, Windows),
        (ids::TOGGLE_STICKY, Windows),
        (ids::TOGGLE_ZOOM_FOCUSED, Windows),
        (ids::ASSIGN_SCRATCHPAD, Windows),
        (ids::TOGGLE_SCRATCHPAD, Windows),
        (ids::TOGGLE_NEW_WINDOWS_TO_MAIN, Windows),
        (ids::INCREASE_WINDOW_MAX_COUNT, Windows),
        (ids::DECREASE_WINDOW_MAX_COUNT, Windows),
        (ids::FOCUS_SCREEN_CW, Monitors),
        (ids::FOCUS_SCREEN_CCW, Monitors),
        (ids::SWAP_SCREEN_CW, Monitors),
        (ids::SWAP_SCREEN_CCW, Monitors),
        (ids::THROW_SPACE_LEFT, Areas),
        (ids::THROW_SPACE_RIGHT, Areas),
        (ids::SELECT_PREVIOUS_WORKSPACE, Areas),
        (ids::TOGGLE_TILING, Session),
        (ids::ENABLE_TILING, Session),
        (ids::DISABLE_TILING, Session),
        (ids::REEVALUATE_WINDOWS, Session),
        (ids::SHOW_SHORTCUTS, Session),
        (ids::RESTORE_WINDOW_POSITIONS, Session),
        (ids::TOGGLE_FOCUS_FOLLOWS_MOUSE, Session),
        (ids::TOGGLE_PRESENTATION_MODE, Session),
        (ids::RELAUNCH_CONTROLLER, Session),
    ]
};

/// The segments of the filter: Main, one per subject with rows, All, Conflicts.
pub fn shortcut_filter_choices(rows: &[CommandShortcutRow]) -> Vec<ShortcutFilter> {
    let mut choices = vec![ShortcutFilter::Primary];
    choices.extend(
        ShortcutSubject::ORDER
            .into_iter()
            .filter(|subject| rows.iter().any(|row| row.subject == *subject))
            .map(ShortcutFilter::Subject),
    );
    choices.push(ShortcutFilter::All);
    choices.push(ShortcutFilter::Conflicts);
    choices
}

/// The commands whose rows pass `filter` and whose `search_text` holds `needle` (lower
/// case; empty holds all); a non-empty needle ignores the filter.
pub fn shortcut_commands_kept(
    rows: &[CommandShortcutRow],
    filter: ShortcutFilter,
    needle: &str,
    search_text: impl Fn(&CommandShortcutRow) -> String,
) -> Vec<String> {
    let filter = if needle.is_empty() {
        filter
    } else {
        ShortcutFilter::All
    };
    filter_command_shortcuts(rows, filter, "")
        .into_iter()
        .map(|index| &rows[index])
        .filter(|row| needle.is_empty() || search_text(row).to_lowercase().contains(needle))
        .map(|row| row.command.clone())
        .collect()
}

/// What a screen reader hears once a row is saved: the combination (empty: the command is
/// off) and, when the session refused it, who holds it after `separator`.
pub fn shortcut_announcement(
    localizer: &Localizer,
    label: &str,
    combination: &str,
    conflict: Option<&str>,
    separator: &str,
) -> String {
    let mut text = if combination.is_empty() {
        localizer.text_with(
            "ui-shortcut-announce-disabled",
            &FluentArgs::from_iter([("action", label)]),
        )
    } else {
        localizer.text_with(
            "ui-shortcut-announce-set",
            &FluentArgs::from_iter([("action", label), ("combination", combination)]),
        )
    };
    if let Some(owner) = conflict {
        text.push_str(separator);
        text.push_str(owner);
    }
    text
}

/// The change that sets the combination of `command`: one of the six main actions sends
/// `SetShortcut`, any other command `SetCommandShortcut`.
pub fn shortcut_change(command: &str, accelerator: String) -> PreferencesChange {
    match ShortcutAction::ALL
        .iter()
        .find(|action| action.action_id() == command)
    {
        Some(&shortcut) => PreferencesChange::SetShortcut {
            shortcut,
            accelerator,
        },
        None => PreferencesChange::SetCommandShortcut {
            command: command.to_owned(),
            accelerator,
        },
    }
}

/// The change `text` makes to the shortcut of `command` and the combination it stands for:
/// empty disables, anything else must be a valid accelerator (`primary` is what `Mod`
/// means) that `reserved` does not claim, or is refused with the localized reason.
pub fn shortcut_change_for_text(
    command: &str,
    text: &str,
    localizer: &Localizer,
    primary: tessera_core::actions::chord::PrimaryModifier,
    reserved: impl Fn(&str) -> bool,
) -> Result<(PreferencesChange, String), crate::ChangeFailure> {
    let raw = text.trim();
    let accelerator = if raw.is_empty() {
        String::new()
    } else {
        super::parse_shortcut(raw, primary)
            .map_err(|error| crate::ChangeFailure::Rejected(error.text(localizer)))?
    };
    if reserved(&accelerator) {
        return Err(crate::ChangeFailure::Rejected(
            localizer.text("ui-shortcut-collision-system"),
        ));
    }
    Ok((shortcut_change(command, accelerator.clone()), accelerator))
}

/// One row of the Base combinations group.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BasePlan {
    pub title: String,
    /// How many shortcuts use it, or how to create it when it is not set.
    pub uses: String,
    /// Whether each key of [`BASE_KEYS`] is ticked.
    pub boxes: [bool; 4],
}

fn holds(group: &Option<Vec<String>>, key: &str) -> bool {
    group
        .as_ref()
        .is_some_and(|keys| keys.iter().any(|name| name == key))
}

/// The four rows of the Base combinations group, in order.
pub fn base_plans(localizer: &Localizer, model: &super::ShortcutsPaneModel) -> Vec<BasePlan> {
    super::describe_modifier_groups(localizer, model)
        .into_iter()
        .zip(&model.modifier_groups)
        .map(|(base, group)| BasePlan {
            title: base.title,
            uses: base.unset.unwrap_or(base.uses),
            boxes: BASE_KEYS.map(|(key, _)| holds(group, key)),
        })
        .collect()
}

/// The change that ticks (`on`) or unticks the box `key` (of [`BASE_KEYS`]) of the
/// group `group` (1..=4): the whole group, or why `modifier_group_error` refuses it.
pub fn base_tick_change(
    model: &super::ShortcutsPaneModel,
    group: u8,
    key: usize,
    on: bool,
) -> Result<PreferencesChange, super::ModifierGroupError> {
    let Some(index) = group
        .checked_sub(1)
        .map(usize::from)
        .filter(|index| *index < model.modifier_groups.len())
    else {
        return Err(super::ModifierGroupError::Empty);
    };
    let current = &model.modifier_groups[index];
    let modifiers: Vec<String> = BASE_KEYS
        .iter()
        .enumerate()
        .filter(|&(n, &(name, _))| if n == key { on } else { holds(current, name) })
        .map(|(_, &(name, _))| name.to_owned())
        .collect();
    match super::modifier_group_error(model, group, &modifiers) {
        Some(error) => Err(error),
        None => Ok(PreferencesChange::SetModifierGroup { group, modifiers }),
    }
}
