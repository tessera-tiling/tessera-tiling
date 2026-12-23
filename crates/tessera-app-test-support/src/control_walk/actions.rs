// SPDX-License-Identifier: GPL-3.0-or-later
//! Entry points offered by the running desk.
use tessera_app::wiring::{App, tray_model, tray_tree};
use tessera_core::actions;
use tessera_ui::tray::TrayAction;

pub fn cli(id: &str) -> String {
    let parsed = tessera_app::parse_args(["do", id]).unwrap_or_else(|e| panic!("do {id}: {e}"));
    let tessera_app::CliMode::Do { action } = parsed.mode else {
        panic!("do {id}")
    };
    assert_eq!(action, id);
    action
}

pub fn menu(app: &App) -> Vec<TrayAction> {
    let (_, tree) = tray_tree(&tray_model(app), &[]);
    tree.nodes()
        .filter(|n| n.enabled)
        .filter_map(|n| n.action.clone())
        .collect()
}

pub fn key(action: &TrayAction) -> Option<&'static str> {
    use actions::ids::*;
    Some(match action {
        TrayAction::ToggleTiling => TOGGLE_TILING,
        TrayAction::SelectLayout(layout) => {
            actions::layout_selection_definitions()
                .iter()
                .find(|d| d.layout == *layout)?
                .id
        }
        TrayAction::Reevaluate => REEVALUATE_WINDOWS,
        TrayAction::RestoreWindowPositions => RESTORE_WINDOW_POSITIONS,
        TrayAction::ArrangeAgain => ENABLE_TILING,
        TrayAction::Relaunch => RELAUNCH_CONTROLLER,
        TrayAction::SelectCustomLayout(_)
        | TrayAction::OpenPreferences
        | TrayAction::OpenPage(_)
        | TrayAction::OpenPermissions
        | TrayAction::CopyReport
        | TrayAction::ResetLayouts
        | TrayAction::UseProfile(_)
        | TrayAction::RestoreSession(_)
        | TrayAction::Quit => return None,
    })
}
