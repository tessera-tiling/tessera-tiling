// SPDX-License-Identifier: GPL-3.0-or-later
//! Workspace assignment rules: the workspace a new window belongs to.

use crate::wiring::{App, WorkspaceWarning};
use tessera_core::conciliation::LayoutConciliator;
use tessera_core::layout::WindowId;
use tessera_core::observed::{
    MoveIntent, MoveOperation, MoveOrigin, ObsSeq, Window, WindowMembership,
};
use tessera_core::rules::{RuleDestination, WindowRuleSet, workspace_ref_for};
use tessera_core::{OutputId, WorkspaceId, WorkspaceRef};

mod placement;
pub(in crate::wiring) use placement::{PendingDestination, advance_destination, queue_destination};

impl App {
    pub(crate) fn monitor_rule_views(&self) -> Vec<tessera_control::MonitorAssignmentView> {
        use tessera_backend::{
            RuleDestinationCapability, RuleDestinationUnavailable, RuleMonitorResolution,
            RuleWorkspaceReach, resolve_rule_monitor,
        };
        use tessera_control::{
            MonitorAssignmentView, MonitorStatus, TitlePatterns, WorkspaceStatus,
        };
        let mut assignments = self.config().monitor_workspace_assignments();
        let Some(first) = assignments.next() else {
            return Vec::new();
        };
        let capability = RuleDestinationCapability::from_report(&self.backend.capabilities());
        std::iter::once(first)
            .chain(assignments)
            .filter_map(|rule| {
                let monitor = rule.monitor()?;
                let resolution =
                    resolve_rule_monitor(&rule.destination.monitor, self.translator.output_keys());
                let workspace = rule.named_workspace();
                let reach = match workspace {
                    Some(id)
                        if !self
                            .state
                            .workspaces
                            .iter()
                            .any(|workspace| workspace.id == id) =>
                    {
                        RuleWorkspaceReach::Missing
                    }
                    _ if capability.monitor
                        && resolution
                            .output()
                            .is_some_and(|id| self.state.spans_workspaces(id)) =>
                    {
                        RuleWorkspaceReach::OnEveryWorkspace
                    }
                    _ => RuleWorkspaceReach::Available,
                };
                let plan = capability.plan(&rule.destination, resolution, reach);
                let mut monitor_status = match resolution {
                    RuleMonitorResolution::Ambiguous => MonitorStatus::Ambiguous,
                    RuleMonitorResolution::Connected(_) => MonitorStatus::Connected,
                    _ => MonitorStatus::Disconnected,
                };
                let mut workspace_status = if workspace.is_some() {
                    WorkspaceStatus::Available
                } else {
                    WorkspaceStatus::Current
                };
                for reason in plan.unavailable() {
                    match reason {
                        RuleDestinationUnavailable::MonitorMove => {
                            monitor_status = MonitorStatus::Unsupported
                        }
                        RuleDestinationUnavailable::MonitorAmbiguous => {
                            monitor_status = MonitorStatus::Ambiguous
                        }
                        RuleDestinationUnavailable::WorkspaceMove => {
                            workspace_status = WorkspaceStatus::Unsupported
                        }
                        RuleDestinationUnavailable::WorkspaceMissing(_) => {
                            workspace_status = WorkspaceStatus::Missing
                        }
                        RuleDestinationUnavailable::WorkspaceOnOutput => {
                            workspace_status = WorkspaceStatus::MonitorSpansWorkspaces
                        }
                    }
                }
                let name = tessera_backend::hide_serial_numbers(monitor.name());
                Some(MonitorAssignmentView {
                    id: rule.id,
                    enabled: rule.enabled,
                    window_titles: TitlePatterns::redacting(&rule.window_titles),
                    workspace: workspace.map(WorkspaceId::raw),
                    monitor: tessera_core::text::sanitize_text(
                        &name,
                        tessera_core::text::WINDOW_LABEL_MAX_CHARS,
                    ),
                    monitor_status,
                    workspace_status,
                })
            })
            .collect()
    }

    /// Whether a workspace assignment can act: the backend can send a window to a workspace.
    /// Without it (macOS has one virtual workspace and no public Spaces API) a rule would be
    /// stored and never obeyed, and one naming a second workspace would blame the user for an
    /// area the desktop does not offer.
    pub(in crate::wiring) fn workspace_assignments_supported(&self) -> bool {
        self.backend.window_workspace_move().is_ok()
    }
}

pub(in crate::wiring) fn supports_destination(app: &App, destination: &RuleDestination) -> bool {
    accepts_destination_edit(app, None, destination)
}

/// Whether an edit may turn the saved destination `held` into `edited` on this system.
pub(in crate::wiring) fn accepts_destination_edit(
    app: &App,
    held: Option<&RuleDestination>,
    edited: &RuleDestination,
) -> bool {
    tessera_backend::RuleDestinationCapability::from_report(&app.backend.capabilities())
        .accepts_edit(held, edited)
}

/// The assignments one observation decided, before they are committed.
///
/// Pattern: Collecting Parameter (Beck). The observation passes it down while
/// it walks the windows, each [`Self::consider`] adds the move or the
/// diagnostic its window leaves, and the observation then calls
/// [`Self::commit`].
///
/// It holds no rule logic: which rule claims a window is
/// `tessera_core::rules::workspace_ref_for`, and the move itself is the
/// conciliator's (it sends, retries and reports it). The warnings it leaves are
/// kept with the session's other diagnostics (`Diagnostics`).
#[derive(Debug, Default)]
pub(crate) struct AssignmentBatch {
    moves: Vec<(WindowId, WorkspaceRef, MoveOperation)>,
    diagnostics: Vec<WorkspaceWarning>,
}

impl AssignmentBatch {
    /// Applies the assignment rules to a window seen for the first time.
    ///
    /// A rule naming one of the `workspace_count` workspaces moves the window
    /// there, unless it is already there; a rule naming a workspace beyond
    /// them leaves a diagnostic instead.
    pub fn consider(
        &mut self,
        window: &Window,
        rules: &WindowRuleSet,
        title: &str,
        workspace_count: usize,
    ) {
        let Some(target) = workspace_ref_for(window, rules, Some(title)) else {
            return;
        };
        if target.id().raw() < workspace_count as u32 {
            if window.observed.membership != WindowMembership::One(target.id()) {
                self.moves.push((
                    window.id(),
                    target,
                    MoveOperation::new(MoveOrigin::Automatic),
                ));
            }
        } else {
            self.diagnostics
                .push(WorkspaceWarning::AssignmentOutOfRange {
                    window: window.id(),
                    index: target.id().raw(),
                });
        }
    }

    /// [`Self::consider`] for a window whose monitor shows the same windows on
    /// every workspace: a rule that claims it leaves a diagnostic and no move.
    pub fn consider_without_workspaces(
        &mut self,
        window: &Window,
        rules: &WindowRuleSet,
        title: &str,
    ) {
        if workspace_ref_for(window, rules, Some(title)).is_some() {
            self.diagnostics
                .push(WorkspaceWarning::AssignmentWithoutWorkspaces {
                    window: window.id(),
                });
        }
    }

    /// The pending workspace intent each decided move leaves on its window:
    /// the window counts on its target until the observation shows it there
    /// or the conciliator gives the order up.
    pub fn intents(
        &self,
        issued_after: ObsSeq,
    ) -> impl Iterator<Item = (WindowId, MoveIntent<WorkspaceId>)> + '_ {
        self.moves.iter().map(move |(window, target, operation)| {
            (
                *window,
                MoveIntent {
                    value: target.id(),
                    issued_after,
                    operation: operation.clone(),
                },
            )
        })
    }

    /// Gives the conciliator a workspace order for each move, which sends the
    /// move, retries it and reports it, and answers the warnings.
    ///
    /// The caller records the matching [`Self::intents`] on the windows.
    pub fn commit(self, conciliator: &mut LayoutConciliator) -> Vec<WorkspaceWarning> {
        for (window, target, operation) in self.moves {
            conciliator.order_workspace_move(window, target.id(), operation);
        }
        self.diagnostics
    }
}

#[cfg(test)]
mod tests {
    mod rule;

    use crate::wiring::session_helpers::{
        NO_WORKSPACE_MOVE_FACTORY, isolated_session, scripted_session,
    };

    #[test]
    fn a_backend_without_the_workspace_move_reports_assignments_unsupported() {
        let dir = tempfile::tempdir().unwrap();
        let without = scripted_session(dir.path().join("a.conf"), &NO_WORKSPACE_MOVE_FACTORY);
        assert!(!without.workspace_assignments_supported());
        let with = isolated_session(dir.path().join("b.conf"));
        assert!(with.workspace_assignments_supported());
    }
}
