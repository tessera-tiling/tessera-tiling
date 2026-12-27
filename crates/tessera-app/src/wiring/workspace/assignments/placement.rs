// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::wiring::frame_conciliation::trace::RelayoutCause;
use tessera_backend::{RuleDestinationCapability, RuleDestinationPlan, RuleDestinationStep};
use tessera_core::conciliation::Order;
use tessera_core::geometry::translate_frame;
use tessera_core::observed::Output;

#[derive(Clone, Copy)]
pub(in crate::wiring) struct PendingDestination {
    plan: RuleDestinationPlan,
    output: OutputId,
    order: Option<Order>,
}

pub(in crate::wiring) fn queue_destination(
    app: &mut App,
    window: &Window,
    destination: &RuleDestination,
    outputs: &[Output],
    workspaces: &[WorkspaceId],
) -> Result<Option<bool>, tessera_backend::RuleDestinationUnavailable> {
    let Some(output) =
        tessera_backend::resolve_rule_monitor(&destination.monitor, app.translator.output_keys())
    else {
        return Ok(None);
    };
    let workspace_on_output = !app.translator.backend_output_id(output).is_some_and(|id| {
        app.backend
            .output_geometry()
            .is_ok_and(|geometry| geometry.spans_workspaces(id))
    });
    let capability = RuleDestinationCapability::from_report(&app.backend.capabilities());
    let plan = capability.plan(destination, Some(output), workspace_on_output)?;
    if let tessera_core::rules::DestinationWorkspace::Named(workspace) = destination.workspace
        && !workspaces.contains(&workspace)
    {
        app.diagnostics
            .add_assignment_warnings(vec![WorkspaceWarning::AssignmentOutOfRange {
                window: window.id(),
                index: workspace.raw(),
            }]);
        return Ok(Some(false));
    }
    let pending = PendingDestination {
        plan,
        output,
        order: None,
    };
    Ok(Some(advance(app, window, outputs, pending)))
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

fn advance(
    app: &mut App,
    window: &Window,
    outputs: &[Output],
    mut pending: PendingDestination,
) -> bool {
    let id = window.id();
    let membership = match window.observed.membership {
        WindowMembership::All => {
            withdraw(app, id, pending.order);
            return false;
        }
        WindowMembership::One(workspace) => Some(workspace),
        _ => None,
    };
    let output = window.observed.output;
    let target = outputs.iter().find(|output| output.id == pending.output);
    if target.is_none() {
        pending.plan = pending.plan.without_monitor();
    }
    let step = pending.plan.next(output, membership);
    let order = match step {
        RuleDestinationStep::MoveToMonitor(_) => {
            if matches!(pending.order, Some(Order::Workspace(_))) {
                withdraw(app, id, pending.order);
                return false;
            }
            let area = |output: &Output| {
                output.work_area(app.state.policy.ignore_menu_bar, app.state.work_area_source)
            };
            let Some((frame, target)) = window.observed.frame.zip(target.and_then(area)) else {
                withdraw(app, id, pending.order);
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
            withdraw(app, id, pending.order);
            return false;
        }
    };
    if let Some(previous) = pending.order {
        if std::mem::discriminant(&previous) == std::mem::discriminant(&order) {
            let live = app
                .frames
                .conciliator
                .orders_view(app.clock.now())
                .into_iter()
                .any(|view| view.window == id && view.order == previous && !view.given_up);
            if !live {
                withdraw(app, id, Some(previous));
                return false;
            }
            app.frames.rule_destinations.insert(id, pending);
            return true;
        }
        withdraw(app, id, Some(previous));
    }
    match order {
        Order::Frame(frame) => app.frames.conciliator.order_frame(id, frame),
        Order::Workspace(workspace) => app
            .frames
            .conciliator
            .order(id, StateOrder::Workspace(workspace)),
        Order::Iconify => unreachable!(),
    }
    pending.order = Some(order);
    app.frames.rule_destinations.insert(id, pending);
    true
}

fn withdraw(app: &mut App, window: WindowId, order: Option<Order>) {
    if let Some(order) = order {
        app.frames.conciliator.withdraw(window, order);
    }
}
