// SPDX-License-Identifier: GPL-3.0-or-later
//! The sample data every reference page shares.

use super::{hold_shortcut, integration, pro_licensed};
use crate::preferences::{PreferencesModel, SessionKind, WindowManagerId};

/// The facts the reference pages share, set on the model of a provider's
/// wiring before a state's `prepare`: the Application page starts at login with the overlay as
/// the notice, the language follows the system, the About page has a session of nine windows
/// and three area rules, the layout cycle is (Columns before Maximized), and the Layouts page
/// lists the prototype's two monitors by name and connector: a large one measured, with
/// Centered suggested for it, and a portrait one estimated. The session holds a licence, so every Pro page is offered with the
/// prototype's sample data: two custom scripts. The log folder and the integration follow the
/// session the About facts of the model name, so a preview sets those first.
pub fn reference(model: &mut PreferencesModel) {
    use crate::preferences::{CustomLayoutRow, CustomLayoutStatus};
    use tessera_core::layout::LayoutId as L;
    pro_licensed(model);
    model.layouts.custom_layouts = ["foco-central", "grade-assimetrica"]
        .map(|id| CustomLayoutRow {
            id: id.to_owned(),
            name: format!("{id}.js"),
            status: CustomLayoutStatus::Loads,
        })
        .to_vec();
    model.application.autostart = crate::autostart::AutostartState::Enabled;
    model.general.notification_style = tessera_settings::NotificationStyle::Hud;
    model.general.language = None;
    // The one combination the prototype's system holds moves a window to the next area. A session
    // without areas lists no such command, so its pages count no conflict.
    model.shortcuts.registration = crate::ShortcutRegistration::Registered;
    hold_shortcut(model, tessera_core::actions::ids::THROW_SPACE_RIGHT);
    model.debug.log_folder = match model.about.session {
        SessionKind::Unreported => None,
        SessionKind::Desktop { .. } => Some("~/.local/state/tessera/".to_owned()),
        SessionKind::MacosAqua { .. } => Some("~/Library/Logs/Tessera/".to_owned()),
        SessionKind::Windows { .. } => Some(r"%LOCALAPPDATA%\Tessera\Logs\".to_owned()),
    };
    if matches!(
        model.about.window_manager,
        WindowManagerId::GnomeShell | WindowManagerId::KWin
    ) {
        integration(model, crate::IntegrationState::Connected);
    }
    model.debug.diagnostic_summary = Some(crate::preferences::DiagnosticSummary {
        outputs: model.outputs.clone(),
        window_count: 9,
        managed_window_count: 9,
        layout: L::Tall,
        scope: crate::preferences::ScopeChoice::AllOutputs,
        arrangement: crate::preferences::ArrangementChoice::Shared,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        tiling_enabled: true,
        divergences: Vec::new(),
        geometry_outcomes: Vec::new(),
        missing_operations: Vec::new(),
        observation_failures: Vec::new(),
        workspace_layout_warnings: Vec::new(),
        workspace_assignment_diagnostics: Vec::new(),
        config_warnings: Vec::new(),
    });
    model.layouts.active_cycle = vec![L::Tall, L::Wide, L::Column, L::Maximized];
    model.layout_suggestions = [
        (
            "DP-2",
            tessera_core::layout::OutputClass::Large,
            697,
            true,
            Some(L::Centered),
        ),
        (
            "DP-0",
            tessera_core::layout::OutputClass::Portrait,
            340,
            false,
            None,
        ),
    ]
    .map(
        |(output, class, width_mm, measured, layout)| crate::preferences::LayoutSuggestionRow {
            output: output.to_owned(),
            name: monitor_label(model, output),
            class,
            width_mm,
            measured,
            layout,
        },
    )
    .to_vec();
    model.workspace_assignment_rows = (1..=3)
        .map(|workspace| crate::preferences::WorkspaceAssignmentRow {
            id: format!("com.example.app{workspace}"),
            window_titles: Vec::new(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(workspace),
            ),
            enabled: true,
        })
        .collect();
}

/// The monitor on `connector` as the Layouts page names it, "Name (connector)", or the
/// connector alone when no monitor has it.
fn monitor_label(model: &PreferencesModel, connector: &str) -> String {
    model
        .monitor_connectors
        .iter()
        .find(|(_, on)| on.as_deref() == Some(connector))
        .and_then(|(id, _)| model.monitors.iter().find(|(monitor, _)| monitor == id))
        .map_or_else(
            || connector.to_owned(),
            |(_, name)| format!("{name} ({connector})"),
        )
}
