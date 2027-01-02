// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::wiring::frame_conciliation::trace::RelayoutCause;
use tessera_backend::{
    BackendOperation, RuleDestinationCapability, RuleDestinationPlan, RuleDestinationStep,
    RuleDestinationUnavailable, RuleMonitorResolution, RuleWorkspaceReach,
};
use tessera_core::conciliation::Order;
use tessera_core::geometry::translate_frame;
use tessera_core::observed::{MoveOperation, Output, WindowMove};

#[derive(Clone)]
pub(in crate::wiring) struct PendingDestination {
    plan: RuleDestinationPlan,
    output: Option<OutputId>,
    order: Option<WindowMove>,
}

pub(in crate::wiring) fn queue_destination(
    app: &mut App,
    window: &Window,
    destination: &RuleDestination,
    outputs: &[Output],
    workspaces: &[WorkspaceId],
) -> Option<bool> {
    let monitor =
        tessera_backend::resolve_rule_monitor(&destination.monitor, app.translator.output_keys());
    if monitor == RuleMonitorResolution::Any {
        return None;
    }
    let mut capability = RuleDestinationCapability::from_report(&app.backend.capabilities());
    if monitor.output() != Some(window.observed.output) && native_owns_frame(window) {
        capability.monitor = false;
    }
    let output = monitor
        .output()
        .filter(|_| capability.monitor)
        .unwrap_or(window.observed.output);
    let spans = app.translator.backend_output_id(output).is_some_and(|id| {
        app.backend
            .output_geometry()
            .is_ok_and(|geometry| geometry.spans_workspaces(id))
    });
    let reach = match destination.workspace {
        tessera_core::DestinationWorkspace::Named(workspace)
            if !workspaces.contains(&workspace) =>
        {
            RuleWorkspaceReach::Missing
        }
        _ if spans => RuleWorkspaceReach::OnEveryWorkspace,
        _ => RuleWorkspaceReach::Available,
    };
    let plan = capability.plan(destination, monitor, reach);
    let window_id = window.id();
    let warnings = plan
        .unavailable()
        .map(|reason| match reason {
            RuleDestinationUnavailable::WorkspaceMissing(workspace) => {
                WorkspaceWarning::AssignmentOutOfRange {
                    window: window_id,
                    index: workspace.raw(),
                }
            }
            RuleDestinationUnavailable::WorkspaceOnOutput => {
                WorkspaceWarning::AssignmentWithoutWorkspaces { window: window_id }
            }
            RuleDestinationUnavailable::MonitorMove => WorkspaceWarning::AssignmentCapability {
                window: window_id,
                operation: BackendOperation::WindowMove,
            },
            RuleDestinationUnavailable::WorkspaceMove => WorkspaceWarning::AssignmentCapability {
                window: window_id,
                operation: BackendOperation::WindowWorkspaceMove,
            },
            RuleDestinationUnavailable::MonitorAmbiguous => {
                WorkspaceWarning::AssignmentAmbiguousMonitor { window: window_id }
            }
        })
        .collect();
    app.diagnostics.add_assignment_warnings(warnings);
    let pending = PendingDestination {
        plan,
        output: plan.output(),
        order: None,
    };
    Some(advance(app, window, outputs, pending))
}

pub(in crate::wiring) fn advance_destination(
    app: &mut App,
    window: &Window,
    outputs: &[Output],
) -> Option<bool> {
    let pending = app.frames.rule_destinations.remove(&window.id())?;
    let keep = advance(app, window, outputs, pending);
    if !keep {
        app.frames.owe(RelayoutCause::WindowTopology);
    }
    Some(keep)
}

fn native_owns_frame(window: &Window) -> bool {
    window.observed.maximized.is_known_true() || window.observed.fullscreen.is_known_true()
}

fn advance(
    app: &mut App,
    window: &Window,
    outputs: &[Output],
    mut pending: PendingDestination,
) -> bool {
    let id = window.id();
    let membership = match window.observed.membership {
        WindowMembership::All => {
            withdraw(app, pending.order);
            return false;
        }
        WindowMembership::One(workspace) => Some(workspace),
        _ => None,
    };
    let output = window.observed.output;
    let target = pending
        .output
        .and_then(|id| outputs.iter().find(|output| output.id == id));
    if target.is_some_and(|target| target.id != output) && native_owns_frame(window) {
        app.diagnostics
            .add_assignment_warnings(vec![WorkspaceWarning::AssignmentCapability {
                window: id,
                operation: BackendOperation::WindowMove,
            }]);
        pending.plan = pending.plan.without_monitor();
        pending.output = None;
    }
    if target.is_none() {
        pending.plan = pending.plan.without_monitor();
    }
    let step = pending.plan.next(output, membership);
    let order = match step {
        RuleDestinationStep::MoveToMonitor(_) => {
            if matches!(pending.order.as_ref(), Some(WindowMove::Workspace { .. })) {
                withdraw(app, pending.order);
                return false;
            }
            let area = |output: &Output| {
                output.work_area(app.state.policy.ignore_menu_bar, app.state.work_area_source)
            };
            let Some((frame, target)) = window.observed.frame.zip(target.and_then(area)) else {
                withdraw(app, pending.order);
                return false;
            };
            let source = outputs
                .iter()
                .find(|candidate| candidate.id == output)
                .and_then(area);
            Order::Frame(translate_frame(frame, source.as_slice(), target))
        }
        RuleDestinationStep::MoveToWorkspace(workspace) => Order::Workspace(workspace),
        RuleDestinationStep::Place => {
            withdraw(app, pending.order);
            return false;
        }
    };
    if let Some(previous) = pending.order.take() {
        let same_slot = matches!(
            (&previous, &order),
            (WindowMove::Output { .. }, Order::Frame(_))
                | (WindowMove::Workspace { .. }, Order::Workspace(_))
        );
        if same_slot {
            if !app.frames.conciliator.move_order_is_live(&previous) {
                withdraw(app, Some(previous));
                return false;
            }
            pending.order = Some(previous);
            app.frames.rule_destinations.insert(id, pending);
            return true;
        }
        withdraw(app, Some(previous));
    }
    let operation = MoveOperation::new(MoveOrigin::Automatic);
    let movement = match (step, order) {
        (RuleDestinationStep::MoveToMonitor(output), Order::Frame(frame)) => {
            app.frames
                .conciliator
                .order_output_move(id, output, frame, operation.clone());
            WindowMove::Output {
                window: id,
                output,
                operation,
            }
        }
        (RuleDestinationStep::MoveToWorkspace(workspace), Order::Workspace(_)) => {
            app.frames
                .conciliator
                .order_workspace_move(id, workspace, operation.clone());
            WindowMove::Workspace {
                window: id,
                workspace,
                operation,
            }
        }
        _ => unreachable!(),
    };
    pending.order = Some(movement);
    app.frames.rule_destinations.insert(id, pending);
    true
}

fn withdraw(app: &mut App, movement: Option<WindowMove>) {
    if let Some(movement) = movement {
        app.frames.conciliator.withdraw_move(&movement);
    }
}

#[cfg(test)]
#[path = "placement/tests.rs"]
mod tests;
