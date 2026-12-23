// SPDX-License-Identifier: GPL-3.0-or-later
//! What the page shows when it opens: the selected card, the destination and the monitors.

use super::super::areas::MonitorTabs;
use crate::preferences::{AreaFilter, AreasState, OpenWindowRow, PreferencesModel};

/// The monitor scopes the page offers: none when cards are already monitors,
/// otherwise the offered monitors keeping `current` when it is still listed and taking the
/// first otherwise.
pub(super) fn tabs_of(
    model: &PreferencesModel,
    state: &AreasState,
    current: Option<u32>,
) -> MonitorTabs {
    let monitors = if state.moves_to_monitors() {
        Vec::new()
    } else {
        model.monitor_move_targets.clone()
    };
    let current = current
        .filter(|id| monitors.iter().any(|(monitor, _)| monitor == id))
        .or_else(|| monitors.first().map(|(id, _)| *id));
    MonitorTabs { current, monitors }
}

/// The state the page opens with: its area cards (or monitors when areas cannot
/// be moved between), the selected card, move destination and monitor scope.
pub(super) fn load(model: &PreferencesModel, rows: &[OpenWindowRow]) -> (AreasState, MonitorTabs) {
    let areas = model
        .workspace_layout_rows
        .iter()
        .map(|row| (row.workspace, row.name.clone()))
        .collect();
    let mut state = AreasState::new(areas, rows, model.active_workspace);
    state.use_monitors_of(model);
    let current = if state.moves_to_monitors() {
        let board = state.board();
        board
            .iter()
            .find(|(id, _)| Some(*id) == model.focused_output)
            .or_else(|| board.first())
            .map(|(id, _)| *id)
    } else {
        state.context_area()
    };
    if let Some(card) = current {
        state.set_filter(AreaFilter::Area(card));
    }
    let destination = if state.moves_to_monitors() {
        state.destinations().first().map(|(id, _)| *id)
    } else {
        state
            .areas()
            .iter()
            .map(|(area, _)| *area)
            .find(|area| Some(*area) != state.context_area())
            .or_else(|| state.context_area())
    };
    state.set_destination(destination);
    let tabs = tabs_of(model, &state, None);
    (state, tabs)
}
