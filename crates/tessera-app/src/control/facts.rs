// SPDX-License-Identifier: GPL-3.0-or-later
//! The session facts the MCP port reads, and the backend operations a job's effects
//! need.

use tessera_backend::{BackendOperation, BackendSession};
use tessera_control::{EffectNeed, SessionFacts, required_operation};
use tessera_core::Session;
use tessera_core::commands::{Command, Effect};
use tessera_core::model::OutputId;

use crate::wiring::App;

/// What a job changes in the session.
pub(super) enum Mutation {
    Commands(Vec<Command>),
    Custom(String),
    Restore,
}

/// The backend operation the protocol's `need` stands for.
pub(super) fn operation(need: EffectNeed) -> BackendOperation {
    match need {
        EffectNeed::FocusRequest => BackendOperation::WindowFocusRequest,
        EffectNeed::Sticky => BackendOperation::WindowSticky,
        EffectNeed::WorkspaceMove => BackendOperation::WindowWorkspaceMove,
        EffectNeed::WorkspaceActivate => BackendOperation::WorkspaceActivate,
        EffectNeed::Minimize => BackendOperation::WindowMinimize,
        EffectNeed::WindowMove => BackendOperation::WindowMove,
    }
}

/// Whether the backend hands out what performs `operation`: its facet for the
/// operations an effect needs (the effects call the facet, not the report),
/// the capability report for the rest.
///
/// Exhaustive on purpose (no `_`), like [`required_operation`]: a new
/// operation does not compile until it says here whether its facet or the
/// report answers, so a facet-backed operation cannot fall into the report.
fn offers(backend: &BackendSession, operation: BackendOperation) -> bool {
    match operation {
        BackendOperation::WindowFocusRequest => backend.window_focus_request().is_ok(),
        BackendOperation::WindowSticky => backend.window_sticky().is_ok(),
        BackendOperation::WindowWorkspaceMove => backend.window_workspace_move().is_ok(),
        BackendOperation::WorkspaceActivate => backend.workspace_activation().is_ok(),
        BackendOperation::WindowMinimize => backend.window_minimize().is_ok(),
        BackendOperation::WindowMove => {
            backend.geometry_request().is_ok() || backend.geometry_submit().is_ok()
        }
        // No effect reaches these through a facet the pre-check guards.
        BackendOperation::WindowEnumerate
        | BackendOperation::WindowObserve
        | BackendOperation::WindowGeometryRead
        | BackendOperation::WindowResize
        | BackendOperation::WindowUnmaximize
        | BackendOperation::WindowMaximize
        | BackendOperation::WindowFocusRead
        | BackendOperation::WorkspaceEnumerate
        | BackendOperation::WorkspaceObserve
        | BackendOperation::OutputEnumerate
        | BackendOperation::OutputGeometryRead
        | BackendOperation::OutputObserve
        | BackendOperation::GlobalHotkeyRegister
        | BackendOperation::GlobalHotkeyUnregister
        | BackendOperation::DecorationRead
        | BackendOperation::DecorationSet
        | BackendOperation::WindowPick
        | BackendOperation::WindowAbove
        | BackendOperation::WindowBackground
        | BackendOperation::WindowFullscreen
        | BackendOperation::WindowInspect
        | BackendOperation::PointerRead
        | BackendOperation::WindowSizeLimitsRead => backend.capabilities().is_available(operation),
    }
}

/// Check the whole batch before workspace validation or a no-op can mask the refusal.
pub(super) fn missing_for_command(
    session: &App,
    command: &tessera_core::Command,
) -> Option<BackendOperation> {
    use tessera_core::Command;
    let need = match command {
        Command::ThrowWorkspace(_) | Command::MoveWindowToWorkspace { .. } => {
            EffectNeed::WorkspaceMove
        }
        Command::SelectPreviousWorkspace => EffectNeed::WorkspaceActivate,
        Command::SetWindowSticky { .. } => EffectNeed::Sticky,
        _ => return None,
    };
    let required = operation(need);
    (!offers(session.backend(), required)).then_some(required)
}

/// The first backend operation `effects` need that the backend lacks.
pub(super) fn missing_operation(session: &App, effects: &[Effect]) -> Option<BackendOperation> {
    let backend = session.backend();
    effects
        .iter()
        .filter_map(required_operation)
        .map(operation)
        .find(|&operation| !offers(backend, operation))
}

impl SessionFacts for App {
    fn state(&self) -> &Session {
        App::state(self)
    }

    fn custom_layout_key(&self) -> Option<&str> {
        self.custom_layout_of(App::state(self).command_output())
            .map(|active| active.key.as_str())
    }

    fn output_names(&self) -> Vec<(OutputId, String)> {
        App::output_names(self)
    }

    fn missing_tiling_operations(&self) -> Vec<&'static str> {
        App::missing_tiling_operations(self)
            .iter()
            .map(|operation| operation.as_str())
            .collect()
    }

    fn available_custom_layouts(&self) -> Vec<String> {
        App::available_custom_layouts(self)
    }

    fn operation_flags(&self) -> Vec<(&'static str, bool)> {
        let backend = self.backend();
        BackendOperation::ALL
            .into_iter()
            .map(|operation| (operation.as_str(), offers(backend, operation)))
            .collect()
    }

    fn reconciliation(&self) -> tessera_core::conciliation::Reconciliation {
        self.last_reconciliation().clone()
    }

    fn orders_view(&self) -> Vec<tessera_core::conciliation::OrderView> {
        App::orders_view(self)
    }

    fn resync_required(&self) -> bool {
        App::resync_required(self)
    }

    fn floating_is_blacklist(&self) -> bool {
        self.config().floating_is_blacklist
    }

    fn floating_rules(&self) -> Vec<(&str, &[String])> {
        self.config()
            .floating
            .iter()
            .map(|bundle| (bundle.bundle_id.as_str(), bundle.window_titles.as_slice()))
            .collect()
    }

    fn monitor_assignments(&self) -> Vec<tessera_control::MonitorAssignmentView> {
        self.monitor_rule_views()
    }

    fn preferences_json(&self) -> Option<serde_json::Value> {
        serde_json::to_value(self.config().preferences().ok()?).ok()
    }
}
