// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the "Areas and windows" page: which windows sit in which area,
//! the filter and the search, the selection, and the move with its undo.
//!
//! The page lists the windows the open-windows provider reports with a
//! placement (the area the observed state puts them in). Nothing here talks
//! to a toolkit or a backend: a provider draws [`AreasState`] and sends one
//! [`crate::preferences::PreferencesChange::MoveWindowToArea`] per step of
//! [`AreasState::plan_move`], then reports what happened to
//! [`AreasState::record_move`]. Whether the view follows the moved window is
//! the core's decision (`follow-space-thrown-windows`), not this state's.

mod board;
mod model;
mod plan;
mod rows;
mod state;
#[cfg(test)]
mod tests;
/// The message ids of the Areas page.
pub mod text {
    /// Marks the card of the area the session is on.
    pub const HERE: tessera_i18n::Message = tessera_i18n::ids::UI_AREAS_HERE;
    /// The "move to" control of a window row.
    pub const MOVE_TO: tessera_i18n::Message = tessera_i18n::ids::UI_AREAS_MOVE_TO;
    /// The accessible name of that control; takes `{ $app }`.
    pub const MOVE_TO_FOR: tessera_i18n::Message = tessera_i18n::ids::UI_AREAS_MOVE_TO_FOR;
    /// Drops the selection.
    pub const CLEAR_SELECTION: tessera_i18n::Message = tessera_i18n::ids::UI_AREAS_CLEAR_SELECTION;
    /// Hint of an empty board.
    pub const EMPTY_HINT: tessera_i18n::Message = tessera_i18n::ids::UI_AREAS_EMPTY_HINT;
    /// The hint under the empty title, when a filter hides every window.
    pub const EMPTY_SEARCH_HINT: tessera_i18n::Message =
        tessera_i18n::ids::UI_AREAS_EMPTY_SEARCH_HINT;
    /// The title over the list of the windows of a card.
    pub const HEADING: tessera_i18n::Message = tessera_i18n::ids::UI_AREAS_HEADING;
    /// The windows of a card that take part in the layout.
    pub const CARD_TILED: tessera_i18n::Message = tessera_i18n::ids::UI_AREAS_CARD_TILED;
    /// The windows of a card that float.
    pub const CARD_FLOATING: tessera_i18n::Message = tessera_i18n::ids::UI_AREAS_CARD_FLOATING;
    /// The size of the area Tessera arranges on a monitor.
    pub const CARD_RESOLUTION: tessera_i18n::Message = tessera_i18n::ids::UI_AREAS_CARD_RESOLUTION;
}
mod wording;

pub use model::{
    AreaCard, AreaFilter, AreaGroup, AreaInitials, AreaMoveOutcome, AreaWindow, BoardTexts,
    CardApps, CardTexts, MoveStep, card_apps, filler_cells, initial_card, layout_options,
    monitor_resolution, monitor_resolution_text,
};
pub use state::AreasState;
pub use wording::{
    empty_list_hint, empty_list_text, group_title, heading_text, listed_windows, selection_text,
    session_description_id,
};

pub(crate) const BOARD_ANCHOR: &str = "session.board";

/// The monitors the page offers as the destination when moving to another area
/// is unavailable (the alternative "move to monitor"); `None` while areas work
/// or when no monitor can receive a window.
pub fn monitor_alternative(
    model: &crate::preferences::PreferencesModel,
) -> Option<&[(u32, String)]> {
    (destination_unavailable(model).is_some() && !model.monitor_move_targets.is_empty())
        .then_some(model.monitor_move_targets.as_slice())
}

/// The monitor cards the board shows instead of areas, and whether they are view-only.
pub(crate) fn board_monitors(
    model: &crate::preferences::PreferencesModel,
) -> Option<(&[(u32, String)], bool)> {
    if let Some(monitors) = monitor_alternative(model) {
        return Some((monitors, false));
    }
    (destination_unavailable(model).is_some() && !model.monitors.is_empty())
        .then_some((model.monitors.as_slice(), true))
}

/// Reason moving selected windows to another area is unavailable.
pub fn destination_unavailable(model: &crate::preferences::PreferencesModel) -> Option<&str> {
    model
        .general
        .unavailable
        .get("workspaces.assignments")
        .map(String::as_str)
}

/// The text under the switch that returns windows with their monitor: it names the workspace only
/// when the session can move a window to one.
pub(crate) fn return_monitor_description(
    model: &crate::preferences::PreferencesModel,
) -> tessera_i18n::Message {
    if destination_unavailable(model).is_none()
        && model
            .general
            .control_offered(crate::preferences::edit::ControlId::FollowThrown.id())
    {
        tessera_i18n::ids::UI_RETURN_MONITOR_WORKSPACE
    } else {
        tessera_i18n::ids::UI_RETURN_MONITOR_PLACE
    }
}
