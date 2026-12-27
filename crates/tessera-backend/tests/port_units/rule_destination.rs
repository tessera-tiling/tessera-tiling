// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use tessera_backend::{
    OutputStorageKey, RuleDestinationCapability, RuleDestinationStep, RuleDestinationUnavailable,
    resolve_rule_monitor,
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
    let plan = FULL.plan(&destination, missing, true).unwrap();
    assert_eq!(
        plan.next(SOURCE, Some(CURRENT)),
        RuleDestinationStep::MoveToWorkspace(NAMED)
    );
    connected.insert(TARGET, identity("panel", "port-a"));
    let found = resolve_rule_monitor(&destination.monitor, &connected);
    let plan = FULL.plan(&destination, found, true).unwrap();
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
    assert_eq!(resolve_rule_monitor(&monitor, &connected), None);
    connected.remove(&SOURCE);
    assert_eq!(resolve_rule_monitor(&monitor, &connected), Some(TARGET));
}

#[test]
fn workspace_and_other_effects_wait_for_the_previous_observed_move() {
    let plan = FULL.plan(&saved(), Some(TARGET), true).unwrap();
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
    let plan = capability.plan(&monitor_only, Some(TARGET), true).unwrap();
    assert_eq!(
        plan.next(SOURCE, None),
        RuleDestinationStep::MoveToMonitor(TARGET)
    );
    assert_eq!(plan.next(TARGET, None), RuleDestinationStep::Place);
    assert_eq!(
        capability.plan(&saved(), Some(TARGET), true),
        Err(RuleDestinationUnavailable::WorkspaceMove)
    );
}

#[test]
fn named_workspace_on_an_output_that_spans_workspaces_is_unavailable() {
    assert_eq!(
        FULL.plan(&saved(), Some(TARGET), false),
        Err(RuleDestinationUnavailable::WorkspaceOnOutput)
    );
}
