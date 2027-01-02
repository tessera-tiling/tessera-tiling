// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use tessera_backend::{
    OutputStorageKey, RuleDestinationCapability, RuleDestinationStep, RuleDestinationUnavailable,
    RuleMonitorResolution, RuleWorkspaceReach, resolve_rule_monitor,
};
use tessera_backend_test_support::assert_eq;
use tessera_core::rules::{
    DestinationMonitor, DestinationWorkspace, RuleDestination, StableMonitor,
};
use tessera_core::{OutputId, WorkspaceId};

const SOURCE: OutputId = OutputId::new(1);
const TARGET: OutputId = OutputId::new(2);
const CURRENT: WorkspaceId = WorkspaceId::new(0);
const NAMED: WorkspaceId = WorkspaceId::new(2);
const FULL: RuleDestinationCapability = RuleDestinationCapability {
    monitor: true,
    workspace: true,
};

fn saved() -> RuleDestination {
    RuleDestination {
        workspace: DestinationWorkspace::Named(NAMED),
        monitor: DestinationMonitor::Stable(StableMonitor::new("panel", "Studio").unwrap()),
    }
}

fn identity(key: &str, alias: &str) -> OutputStorageKey {
    OutputStorageKey {
        key: key.into(),
        names: vec![key.into(), alias.into()],
        with_handle: None,
    }
}

#[test]
fn reconnecting_uses_the_same_saved_key_without_moving_when_absent() {
    let destination = saved();
    let mut connected = BTreeMap::new();
    let missing = resolve_rule_monitor(&destination.monitor, &connected);
    let plan = FULL.plan(&destination, missing, RuleWorkspaceReach::Available);
    assert_eq!(
        plan.next(SOURCE, Some(CURRENT)),
        RuleDestinationStep::MoveToWorkspace(NAMED)
    );
    connected.insert(TARGET, identity("panel", "port-a"));
    let found = resolve_rule_monitor(&destination.monitor, &connected);
    let plan = FULL.plan(&destination, found, RuleWorkspaceReach::Available);
    assert_eq!(
        plan.next(SOURCE, Some(CURRENT)),
        RuleDestinationStep::MoveToMonitor(TARGET)
    );
}

#[test]
fn shared_edid_does_not_select_an_arbitrary_twin() {
    let monitor = saved().monitor;
    let mut connected = BTreeMap::from([
        (SOURCE, identity("panel-port-a", "panel")),
        (TARGET, identity("panel-port-b", "panel")),
    ]);
    assert_eq!(
        resolve_rule_monitor(&monitor, &connected),
        RuleMonitorResolution::Ambiguous
    );
    connected.remove(&SOURCE);
    assert_eq!(
        resolve_rule_monitor(&monitor, &connected),
        RuleMonitorResolution::Connected(TARGET)
    );
}

#[test]
fn workspace_and_other_effects_wait_for_the_previous_observed_move() {
    let plan = FULL.plan(
        &saved(),
        RuleMonitorResolution::Connected(TARGET),
        RuleWorkspaceReach::Available,
    );
    assert_eq!(
        plan.next(SOURCE, Some(CURRENT)),
        RuleDestinationStep::MoveToMonitor(TARGET)
    );
    // Delivery without a new observation leaves the monitor step pending.
    assert_eq!(
        plan.next(SOURCE, Some(CURRENT)),
        RuleDestinationStep::MoveToMonitor(TARGET)
    );
    assert_eq!(
        plan.next(TARGET, Some(CURRENT)),
        RuleDestinationStep::MoveToWorkspace(NAMED)
    );
    assert_eq!(plan.next(TARGET, Some(NAMED)), RuleDestinationStep::Place);
}

#[test]
fn keeping_the_current_workspace_does_not_require_workspace_moves() {
    let monitor_only = RuleDestination {
        workspace: DestinationWorkspace::Current,
        ..saved()
    };
    let capability = RuleDestinationCapability {
        workspace: false,
        ..FULL
    };
    let plan = capability.plan(
        &monitor_only,
        RuleMonitorResolution::Connected(TARGET),
        RuleWorkspaceReach::Available,
    );
    assert_eq!(
        plan.next(SOURCE, None),
        RuleDestinationStep::MoveToMonitor(TARGET)
    );
    assert_eq!(plan.next(TARGET, None), RuleDestinationStep::Place);
    let plan = capability.plan(
        &saved(),
        RuleMonitorResolution::Connected(TARGET),
        RuleWorkspaceReach::Available,
    );
    assert_eq!(
        plan.next(SOURCE, None),
        RuleDestinationStep::MoveToMonitor(TARGET)
    );
    assert_eq!(plan.next(TARGET, None), RuleDestinationStep::Place);
    assert_eq!(
        plan.unavailable().collect::<Vec<_>>(),
        [RuleDestinationUnavailable::WorkspaceMove]
    );
}

#[test]
fn named_workspace_on_an_output_that_spans_workspaces_is_unavailable() {
    let plan = FULL.plan(
        &saved(),
        RuleMonitorResolution::Connected(TARGET),
        RuleWorkspaceReach::OnEveryWorkspace,
    );
    assert_eq!(
        plan.next(SOURCE, Some(CURRENT)),
        RuleDestinationStep::MoveToMonitor(TARGET)
    );
    assert_eq!(plan.next(TARGET, Some(CURRENT)), RuleDestinationStep::Place);
}

#[test]
fn a_session_that_cannot_move_monitors_still_moves_to_the_named_workspace() {
    let capability = RuleDestinationCapability {
        monitor: false,
        ..FULL
    };
    let plan = capability.plan(
        &saved(),
        RuleMonitorResolution::Connected(TARGET),
        RuleWorkspaceReach::Available,
    );
    assert_eq!(
        plan.next(SOURCE, Some(CURRENT)),
        RuleDestinationStep::MoveToWorkspace(NAMED)
    );
}

#[test]
fn a_missing_workspace_does_not_prevent_monitor_placement() {
    let plan = FULL.plan(
        &saved(),
        RuleMonitorResolution::Connected(TARGET),
        RuleWorkspaceReach::Missing,
    );
    assert_eq!(
        plan.next(SOURCE, Some(CURRENT)),
        RuleDestinationStep::MoveToMonitor(TARGET)
    );
    assert_eq!(plan.next(TARGET, Some(CURRENT)), RuleDestinationStep::Place);
    assert_eq!(
        plan.unavailable().collect::<Vec<_>>(),
        [RuleDestinationUnavailable::WorkspaceMissing(NAMED)]
    );
}

#[test]
fn an_unavailable_monitor_does_not_make_a_monitor_only_rule_savable() {
    let monitor_only = RuleDestination {
        workspace: DestinationWorkspace::Current,
        ..saved()
    };
    let no_monitor = RuleDestinationCapability {
        monitor: false,
        ..FULL
    };
    assert!(!no_monitor.supports_any(&monitor_only));
    assert!(no_monitor.supports_any(&saved()));
}

#[test]
fn an_edit_may_leave_a_part_out_but_not_ask_for_an_unavailable_one() {
    let no_workspace = RuleDestinationCapability {
        workspace: false,
        ..FULL
    };
    let workspace = |raw| RuleDestination::named(WorkspaceId::new(raw));
    let held = saved();
    let accepts = |held: Option<&RuleDestination>, edited: RuleDestination| {
        no_workspace.accepts_edit(held, &edited)
    };

    assert!(
        accepts(Some(&held), workspace(2)),
        "the monitor is left out"
    );
    assert!(
        accepts(Some(&workspace(2)), workspace(2)),
        "nothing changed"
    );
    assert!(!accepts(Some(&held), workspace(1)), "another workspace");
    assert!(!accepts(None, workspace(2)), "a new destination");
    let nothing = RuleDestination {
        workspace: DestinationWorkspace::Current,
        monitor: DestinationMonitor::Any,
    };
    assert!(!accepts(Some(&held), nothing), "no destination is left");
}
