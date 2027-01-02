// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut rows the Shortcuts section lists, filters and marks as conflicting.

use tessera_i18n::Localizer;

use super::{AdjustmentDestination, ShortcutSubject};
use crate::preferences::*;

/// One shortcut row, shown for editing.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShortcutRowDescription {
    /// The underlying action configured by this row.
    pub action: ShortcutAction,
    /// Stable key of the row.
    pub key: String,
    /// Localized name of the command.
    pub label: String,
    /// The current accelerator, in the shortcut syntax.
    pub accelerator: String,
    /// Where the adjustment ends up.
    pub destination: AdjustmentDestination,
    /// Why the row cannot be edited, empty when it is editable.
    pub unavailable_reason: String,
    /// Who holds this row's combination, when the display server refused it.
    pub conflict: Option<String>,
}

/// Which rows of the Shortcuts page a filter keeps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShortcutFilter {
    /// The main commands.
    Primary,
    /// Every row.
    All,
    /// The rows of one group.
    Subject(ShortcutSubject),
    /// Only the rows whose combination collides.
    Conflicts,
}

impl ShortcutFilter {
    /// The caption of the chip that selects this filter; `Conflicts` shows
    /// how many rows collide (`conflicts`), and no number when none does.
    pub fn caption(self, localizer: &Localizer, conflicts: usize) -> String {
        match self {
            Self::Primary => localizer.text("ui-shortcuts-filter-primary"),
            Self::All => localizer.text("ui-shortcuts-filter-all"),
            Self::Subject(subject) => localizer.text(subject.title_id().as_str()),
            Self::Conflicts if conflicts == 0 => localizer.text("ui-shortcuts-group-conflicts"),
            Self::Conflicts => {
                let mut args = tessera_i18n::FluentArgs::new();
                args.set("count", conflicts as u128);
                localizer.text_with("ui-shortcuts-filter-conflicts", &args)
            }
        }
    }
}

/// Indices of the `rows` that pass `filter` and match `query` (label or
/// accelerator, ignoring case and accents), in row order.
pub fn filter_shortcuts(
    rows: &[ShortcutRowDescription],
    filter: ShortcutFilter,
    query: &str,
) -> Vec<usize> {
    let query = crate::preferences::navigation::normalize(query);
    rows.iter()
        .enumerate()
        .filter(|(_, row)| match filter {
            ShortcutFilter::Primary | ShortcutFilter::All => true,
            ShortcutFilter::Subject(subject) => ShortcutSubject::of(row.action) == subject,
            ShortcutFilter::Conflicts => row.conflict.is_some(),
        })
        .filter(|(_, row)| {
            crate::preferences::navigation::normalize(&row.label).contains(&query)
                || crate::preferences::navigation::normalize(&row.accelerator).contains(&query)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Puts each collision of the session on the row of its action.
pub fn mark_shortcut_conflicts(
    rows: &mut [ShortcutRowDescription],
    shortcuts: &crate::preferences::ShortcutsPaneModel,
) {
    for row in rows {
        row.conflict = shortcuts
            .collisions
            .iter()
            .find(|collision| collision.command == row.action.action_id())
            .map(|collision| collision.owner.clone());
    }
}

/// Describes every configurable shortcut as an editable row saved in configuration.
pub fn describe_shortcuts(localizer: &Localizer) -> Vec<ShortcutRowDescription> {
    ShortcutAction::ALL
        .iter()
        .copied()
        .map(|action| ShortcutRowDescription {
            action,
            key: format!("shortcuts.{}", action.action_id()),
            label: localizer.text(action.message_id().as_str()),
            accelerator: crate::preferences::default_shortcuts()
                .into_iter()
                .find(|row| row.action == action)
                .map(|row| row.accelerator)
                .unwrap_or_default(),
            destination: AdjustmentDestination::SavedInConfiguration,
            unavailable_reason: String::new(),
            conflict: None,
        })
        .collect()
}

/// One command of the Shortcuts page, whether or not it is one of the six
/// configurable actions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandShortcutRow {
    /// Id of the command, as [`command_ids`] lists it.
    pub command: String,
    /// The command named in the active language.
    pub label: String,
    /// The current accelerator, in the shortcut syntax; empty when the command is off.
    pub accelerator: String,
    /// The group of the row.
    pub subject: ShortcutSubject,
    /// Whether the command is a main one: `ShortcutAction::ALL` or `show-shortcuts`.
    pub primary: bool,
    /// Who holds this row's combination, when the display server refused it.
    pub conflict: Option<String>,
}

/// Every command id of the Shortcuts page. The numbered `swap-screen-N` is the
/// same command as `throw-screen-N`, so it has no row of its own (`swap-screen-cw`
/// and `swap-screen-ccw` are other commands and keep theirs).
pub fn command_ids() -> Vec<String> {
    tessera_core::actions::action_ids()
        .into_iter()
        .chain(tessera_core::actions::unbound_layout_ids())
        .filter(|id| {
            !matches!(
                tessera_core::actions::parse_indexed(id),
                Some((tessera_core::actions::IndexedFamily::SwapScreen, _))
            )
        })
        .collect()
}

/// The commands of the Shortcuts page, in the groups and order of the
/// page. The other ids of [`command_ids`]
/// (`toggle-sticky`, `toggle-new-windows-to-main`, `*-window-max-count`,
/// `command1`..`command4`, `throw-space-11`..) keep working from the
/// configuration file without a row.
fn page_command_ids() -> Vec<String> {
    use tessera_core::actions::ids;
    let named = |list: &[&str]| list.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    let mut out = named(&[ids::CYCLE_LAYOUT, ids::CYCLE_LAYOUT_BACKWARD]);
    out.extend(
        tessera_core::actions::layout_selection_definitions()
            .iter()
            .map(|row| row.id.to_owned()),
    );
    out.push(ids::DISPLAY_CURRENT_LAYOUT.to_owned());
    out.extend(tessera_core::actions::unbound_layout_ids());
    out.extend(named(&[
        ids::SHRINK_MAIN,
        ids::EXPAND_MAIN,
        ids::INCREASE_MAIN,
        ids::DECREASE_MAIN,
        ids::TOGGLE_FLOAT,
        ids::TOGGLE_ZOOM_FOCUSED,
        ids::ASSIGN_SCRATCHPAD,
        ids::TOGGLE_SCRATCHPAD,
        ids::FOCUS_MAIN,
        ids::FOCUS_CW,
        ids::FOCUS_CCW,
        ids::FOCUS_PREVIOUS_WINDOW,
        ids::FOCUS_LEFT,
        ids::FOCUS_RIGHT,
        ids::FOCUS_UP,
        ids::FOCUS_DOWN,
        ids::SWAP_CW,
        ids::SWAP_CCW,
        ids::SWAP_MAIN,
        ids::SWAP_LEFT,
        ids::SWAP_RIGHT,
        ids::SWAP_UP,
        ids::SWAP_DOWN,
        ids::FOCUS_SCREEN_CW,
        ids::FOCUS_SCREEN_CCW,
        ids::SWAP_SCREEN_CW,
        ids::SWAP_SCREEN_CCW,
    ]));
    for index in 1..=tessera_core::actions::MAX_SCREEN_ACTION {
        out.push(format!("focus-screen-{index}"));
        out.push(format!("throw-screen-{index}"));
    }
    out.extend(named(&[
        ids::SELECT_PREVIOUS_WORKSPACE,
        ids::THROW_SPACE_LEFT,
        ids::THROW_SPACE_RIGHT,
    ]));
    out.extend(
        (1..=tessera_core::actions::MAX_SPACE_ACTION).map(|index| format!("throw-space-{index}")),
    );
    out.extend(named(&[
        ids::TOGGLE_TILING,
        ids::ENABLE_TILING,
        ids::DISABLE_TILING,
        ids::TOGGLE_PRESENTATION_MODE,
        ids::REEVALUATE_WINDOWS,
        ids::SHOW_SHORTCUTS,
        ids::RESTORE_WINDOW_POSITIONS,
        ids::TOGGLE_FOCUS_FOLLOWS_MOUSE,
        ids::RELAUNCH_CONTROLLER,
    ]));
    out
}

/// One row per command of the page, in the order. Without areas
/// (`workspaces.assignments` not offered) the area commands are left out.
/// A collision lands on the row of its command; one of a command without a
/// row lands on the rows that hold the same combination, so it never hides.
pub fn describe_command_shortcuts(
    localizer: &Localizer,
    model: &crate::preferences::PreferencesModel,
) -> Vec<CommandShortcutRow> {
    let page = page_command_ids();
    page.iter()
        .filter(|id| row_listed(model, id))
        .map(|id| {
            let subject = ShortcutSubject::of_command(id)
                .expect("every command of the page has a subject in the core table");
            let accelerator = row_accelerator(model, id);
            let conflict = model
                .shortcuts
                .collisions
                .iter()
                .find(|collision| lands_on(collision, id, &accelerator, &page))
                .map(|collision| collision.owner.clone());
            CommandShortcutRow {
                label: crate::preferences::command_label(id, localizer),
                primary: id == tessera_core::actions::ids::SHOW_SHORTCUTS
                    || ShortcutAction::ALL
                        .iter()
                        .any(|action| action.action_id() == id),
                command: id.clone(),
                accelerator,
                subject,
                conflict,
            }
        })
        .collect()
}

/// Whether the page lists the row of `id`: the area commands only with areas.
fn row_listed(model: &crate::preferences::PreferencesModel, id: &str) -> bool {
    ShortcutSubject::of_command(id) != Some(ShortcutSubject::Areas)
        || model.general.control_offered("workspaces.assignments")
}

fn row_accelerator(model: &crate::preferences::PreferencesModel, id: &str) -> String {
    model
        .shortcuts
        .command_accelerators
        .get(id)
        .cloned()
        .unwrap_or_default()
}

/// Whether `collision` shows on the row of `id`: it is the row's command, or a command with no
/// row that holds the row's combination.
fn lands_on(
    collision: &crate::preferences::ShortcutCollisionRow,
    id: &str,
    accelerator: &str,
    page: &[String],
) -> bool {
    collision.command == id
        || (!accelerator.is_empty()
            && collision.accelerator == accelerator
            && !page.contains(&collision.command))
}

/// The collisions some row of the Shortcuts page shows: the one source of every conflict count
/// (the Conflicts segment, About's heading, warnings and link). A collision of a row the page
/// omits (the areas, where the system offers none) is not a conflict the user can see or fix.
pub fn shown_collisions(
    model: &crate::preferences::PreferencesModel,
) -> Vec<&crate::preferences::ShortcutCollisionRow> {
    let page = page_command_ids();
    model
        .shortcuts
        .collisions
        .iter()
        .filter(|collision| {
            !matches!(
                model.shortcuts.collision_holders.get(&collision.command),
                Some(None)
            )
        })
        .filter(|collision| {
            page.iter().any(|id| {
                row_listed(model, id) && lands_on(collision, id, &row_accelerator(model, id), &page)
            })
        })
        .collect()
}

/// Who holds the combination of a shown collision: the owner's name when the session knows it,
/// else what the row says.
pub fn collision_holder(
    shortcuts: &crate::preferences::ShortcutsPaneModel,
    collision: &crate::preferences::ShortcutCollisionRow,
) -> String {
    shortcuts
        .collision_holders
        .get(&collision.command)
        .cloned()
        .flatten()
        .unwrap_or_else(|| collision.owner.clone())
}

/// Positions in `rows` that pass `filter`; a non-empty `query` (label or
/// accelerator, ignoring case, accents and the spaces and signs of a
/// combination; `ctrl+k` or `Ctrl + K` finds canonical `<Control>k`. A non-empty query
/// ignores the filter.
pub fn filter_command_shortcuts(
    rows: &[CommandShortcutRow],
    filter: ShortcutFilter,
    query: &str,
) -> Vec<usize> {
    use crate::preferences::navigation::normalize;
    let query = normalize(query.trim());
    let combination = query.split_whitespace().collect::<String>();
    let control_alias = combination
        .strip_prefix("ctrl")
        .map(|rest| format!("control{rest}"));
    rows.iter()
        .enumerate()
        .filter(|(_, row)| {
            if query.is_empty() {
                match filter {
                    ShortcutFilter::Primary => row.primary,
                    ShortcutFilter::All => true,
                    ShortcutFilter::Subject(subject) => row.subject == subject,
                    ShortcutFilter::Conflicts => row.conflict.is_some(),
                }
            } else {
                let accelerator = normalize(&row.accelerator)
                    .split_whitespace()
                    .collect::<String>();
                normalize(&row.label).contains(&query)
                    || accelerator.contains(&combination)
                    || control_alias
                        .as_ref()
                        .is_some_and(|alias| accelerator.contains(alias))
            }
        })
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_command_is_listed_once_and_each_group_has_rows() {
        let ids = page_command_ids();
        for index in 1..=tessera_core::actions::MAX_SPACE_ACTION {
            assert!(ids.contains(&format!("throw-space-{index}")));
        }
        assert!(!ids.contains(&format!(
            "throw-space-{}",
            tessera_core::actions::MAX_SPACE_ACTION + 1
        )));
        for expected in [
            "focus-left",
            "focus-right",
            "focus-up",
            "focus-down",
            "swap-left",
            "swap-right",
            "swap-up",
            "swap-down",
            "focus-previous-window",
            "select-previous-workspace",
            "toggle-presentation-mode",
            "toggle-zoom-focused",
            "assign-scratchpad",
            "toggle-scratchpad",
        ] {
            assert!(
                ids.iter().any(|id| id == expected),
                "missing {expected} from page_command_ids"
            );
        }

        let unique: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len());
        for group in [
            ShortcutSubject::Layouts,
            ShortcutSubject::Windows,
            ShortcutSubject::Monitors,
            ShortcutSubject::Session,
        ] {
            assert!(
                ids.iter()
                    .any(|id| ShortcutSubject::of_command(id) == Some(group))
            );
        }
    }
}
