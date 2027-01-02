// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashSet;
use std::time::Instant;

use tessera_core::conciliation::{Correction, LayoutConciliator, ObservedWindow, RetryPolicy};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::observed::Window;
use tessera_core::rules::{WindowRuleSet, WorkspaceRule};
use tessera_core::{DisplayId, OutputId, WorkspaceId, WorkspaceScope};

use super::super::AssignmentBatch;
use crate::wiring::WorkspaceWarning;
use crate::wiring::diagnostics::Diagnostics;

fn window(id: u64, workspace: u32) -> Window {
    let mut w = Window::new(
        WindowId::new(id),
        OutputId::new(0),
        WorkspaceId::new(workspace),
    );
    w.observed.frame = Some(Rect::new(0, 0, 400, 300).unwrap());
    w.observed.identity.instance = "editor".into();
    w.observed.identity.class = "EditorApp".into();
    w
}

fn rules(workspace: u32) -> WindowRuleSet {
    WindowRuleSet {
        workspace_rules: vec![WorkspaceRule {
            enabled: true,
            id: "editor*".into(),
            window_titles: Vec::new(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(workspace),
            ),
            scope: None,
        }],
        ..WindowRuleSet::default()
    }
}

fn batch_movement(batch: &AssignmentBatch) -> Option<tessera_core::observed::WindowMove> {
    batch
        .intents(tessera_core::observed::ObsSeq::default())
        .next()
        .map(
            |(window, intent)| tessera_core::observed::WindowMove::Workspace {
                window,
                workspace: intent.value,
                operation: intent.operation,
            },
        )
}

fn corrections(conciliator: &mut LayoutConciliator, window: u64) -> Vec<Correction> {
    let observed = [ObservedWindow {
        window: WindowId::new(window),
        frame: Rect::new(0, 0, 400, 300).unwrap(),
        workspace: WorkspaceId::new(0),
        mapped: true,
        fullscreen: false,
    }];
    conciliator
        .reconcile(&observed, &HashSet::new(), Instant::now())
        .corrections
}

#[test]
fn a_rule_naming_another_workspace_orders_the_move() {
    let mut diagnostics = Diagnostics::default();
    let mut conciliator = LayoutConciliator::new(RetryPolicy::default());
    let mut batch = AssignmentBatch::default();
    batch.consider(&window(7, 0), &rules(2), "Editor", 4);
    let movement = batch_movement(&batch);
    diagnostics.add_assignment_warnings(batch.commit(&mut conciliator));
    assert_eq!(
        corrections(&mut conciliator, 7),
        vec![Correction::MoveToWorkspace {
            window: WindowId::new(7),
            workspace: WorkspaceId::new(2),
            movement: movement.clone(),
        }]
    );
    assert!(diagnostics.assignment_warnings().is_empty());
}

#[test]
fn a_move_leaves_a_pending_workspace_intent_for_its_window_only() {
    let mut batch = AssignmentBatch::default();
    batch.consider(&window(7, 0), &rules(2), "Editor", 4);
    batch.consider(&window(8, 2), &rules(2), "Editor", 4);
    let seq = tessera_core::observed::ObsSeq::default();
    let intents: Vec<_> = batch.intents(seq).collect();
    assert_eq!(intents.len(), 1);
    assert_eq!(intents[0].0, WindowId::new(7));
    assert_eq!(intents[0].1.value, WorkspaceId::new(2));
    assert_eq!(intents[0].1.issued_after, seq);
}
#[test]
fn a_window_already_on_its_workspace_or_without_a_rule_is_left_alone() {
    let mut diagnostics = Diagnostics::default();
    let mut conciliator = LayoutConciliator::new(RetryPolicy::default());
    let mut batch = AssignmentBatch::default();
    batch.consider(&window(7, 2), &rules(2), "Editor", 4);
    batch.consider(&window(8, 0), &WindowRuleSet::default(), "Editor", 4);
    diagnostics.add_assignment_warnings(batch.commit(&mut conciliator));
    assert!(corrections(&mut conciliator, 7).is_empty());
    assert!(corrections(&mut conciliator, 8).is_empty());
    assert!(diagnostics.assignment_warnings().is_empty());
}

#[test]
fn a_rule_naming_a_missing_workspace_is_a_diagnostic_not_an_order() {
    let mut diagnostics = Diagnostics::default();
    let mut conciliator = LayoutConciliator::new(RetryPolicy::default());
    let mut batch = AssignmentBatch::default();
    batch.consider(&window(7, 0), &rules(4), "Editor", 4);
    diagnostics.add_assignment_warnings(batch.commit(&mut conciliator));
    assert!(corrections(&mut conciliator, 7).is_empty());
    assert_eq!(
        diagnostics.assignment_warnings(),
        [WorkspaceWarning::AssignmentOutOfRange {
            window: WindowId::new(7),
            index: 4,
        }]
    );
}

#[test]
fn a_rule_refined_by_a_title_claims_only_the_windows_with_that_title() {
    let refined = WindowRuleSet {
        workspace_rules: vec![WorkspaceRule {
            enabled: true,
            id: "editor*".into(),
            window_titles: vec!["Inbox".into()],
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(2),
            ),
            scope: None,
        }],
        ..WindowRuleSet::default()
    };
    let mut diagnostics = Diagnostics::default();
    let mut conciliator = LayoutConciliator::new(RetryPolicy::default());
    let mut batch = AssignmentBatch::default();
    batch.consider(&window(7, 0), &refined, "Inbox - Mail", 4);
    batch.consider(&window(8, 0), &refined, "Compose", 4);
    let movement = batch_movement(&batch);
    diagnostics.add_assignment_warnings(batch.commit(&mut conciliator));
    assert_eq!(
        corrections(&mut conciliator, 7),
        vec![Correction::MoveToWorkspace {
            window: WindowId::new(7),
            workspace: WorkspaceId::new(2),
            movement: movement.clone(),
        }],
        "the window whose title matches is claimed"
    );
    assert!(
        corrections(&mut conciliator, 8).is_empty(),
        "the same application with another title is left alone"
    );
}

#[test]
fn diagnostics_accumulate_across_observations() {
    let mut diagnostics = Diagnostics::default();
    let mut conciliator = LayoutConciliator::new(RetryPolicy::default());
    for id in [7, 8] {
        let mut batch = AssignmentBatch::default();
        batch.consider(&window(id, 0), &rules(9), "Editor", 4);
        diagnostics.add_assignment_warnings(batch.commit(&mut conciliator));
    }
    assert_eq!(
        diagnostics.assignment_warnings(),
        [7, 8].map(|id| WorkspaceWarning::AssignmentOutOfRange {
            window: WindowId::new(id),
            index: 9,
        })
    );
}

#[test]
fn a_gone_window_takes_its_diagnostic_with_it() {
    let mut diagnostics = Diagnostics::default();
    let mut conciliator = LayoutConciliator::new(RetryPolicy::default());
    let mut batch = AssignmentBatch::default();
    for id in [7, 8] {
        batch.consider(&window(id, 0), &rules(9), "Editor", 4);
    }
    diagnostics.add_assignment_warnings(batch.commit(&mut conciliator));
    diagnostics.retain_assignment_warnings(|window| window != WindowId::new(7));
    assert_eq!(
        diagnostics.assignment_warnings(),
        [WorkspaceWarning::AssignmentOutOfRange {
            window: WindowId::new(8),
            index: 9,
        }]
    );
}

fn scoped_rules(scope: WorkspaceScope) -> WindowRuleSet {
    WindowRuleSet {
        workspace_rules: vec![WorkspaceRule::scoped("editor*", 2, scope)],
        ..WindowRuleSet::default()
    }
}

#[test]
fn a_rule_in_the_other_scopes_still_orders_the_move() {
    let titled = |scope| WindowRuleSet {
        workspace_rules: vec![WorkspaceRule {
            enabled: true,
            id: "editor*".into(),
            window_titles: vec!["Editor".into()],
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(2),
            ),
            scope,
        }],
        ..WindowRuleSet::default()
    };
    for rules in [
        scoped_rules(WorkspaceScope::Global),
        scoped_rules(WorkspaceScope::PerDisplay(DisplayId::new(0))),
        scoped_rules(WorkspaceScope::VisibleOnly),
        titled(Some(WorkspaceScope::Global)),
    ] {
        let mut conciliator = LayoutConciliator::new(RetryPolicy::default());
        let mut batch = AssignmentBatch::default();
        batch.consider(&window(7, 0), &rules, "Editor", 4);
        let movement = batch_movement(&batch);
        batch.commit(&mut conciliator);
        assert_eq!(
            corrections(&mut conciliator, 7),
            vec![Correction::MoveToWorkspace {
                window: WindowId::new(7),
                workspace: WorkspaceId::new(2),
                movement: movement.clone(),
            }]
        );
    }
}

#[test]
fn an_output_scoped_rule_claims_only_the_windows_of_that_output() {
    // `window()` sits on output 0.
    for (output, ordered) in [(0, true), (1, false)] {
        let rules = scoped_rules(WorkspaceScope::PerOutput(OutputId::new(output)));
        let mut conciliator = LayoutConciliator::new(RetryPolicy::default());
        let mut batch = AssignmentBatch::default();
        batch.consider(&window(7, 0), &rules, "Editor", 4);
        batch.commit(&mut conciliator);
        assert_eq!(
            !corrections(&mut conciliator, 7).is_empty(),
            ordered,
            "a rule of output {output}"
        );
    }
}

#[test]
fn a_rule_without_an_id_claims_nothing_and_the_next_rule_decides() {
    let rules = WindowRuleSet {
        workspace_rules: vec![
            WorkspaceRule {
                enabled: true,
                id: String::new(),
                window_titles: Vec::new(),
                destination: tessera_core::rules::RuleDestination::named(
                    tessera_core::model::WorkspaceId::new(1),
                ),
                scope: None,
            },
            WorkspaceRule::scoped("editor*", 2, WorkspaceScope::Global),
        ],
        ..WindowRuleSet::default()
    };
    let mut conciliator = LayoutConciliator::new(RetryPolicy::default());
    let mut batch = AssignmentBatch::default();
    batch.consider(&window(7, 0), &rules, "Editor", 4);
    let movement = batch_movement(&batch);
    batch.commit(&mut conciliator);
    assert_eq!(
        corrections(&mut conciliator, 7),
        vec![Correction::MoveToWorkspace {
            window: WindowId::new(7),
            workspace: WorkspaceId::new(2),
            movement: movement.clone(),
        }]
    );
}
#[test]
fn a_stable_monitor_resolves_by_key_and_missing_monitor_falls_back_to_current() {
    let current = OutputId::new(0);
    let target = OutputId::new(1);
    let keys = std::collections::BTreeMap::from([
        (
            current,
            tessera_backend::OutputStorageKey {
                key: "primary-key".into(),
                names: vec!["HDMI-1".into()],
                with_handle: None,
            },
        ),
        (
            target,
            tessera_backend::OutputStorageKey {
                key: "target-key".into(),
                names: vec!["DP-2".into()],
                with_handle: None,
            },
        ),
    ]);
    let selected = tessera_core::rules::RuleDestination::current_on(
        tessera_core::rules::StableMonitor::new("target-key", "Display two").unwrap(),
    );
    assert_eq!(
        tessera_backend::resolve_rule_monitor(&selected.monitor, &keys),
        tessera_backend::RuleMonitorResolution::Connected(target)
    );
    let missing = tessera_core::rules::RuleDestination::current_on(
        tessera_core::rules::StableMonitor::new("missing-key", "Disconnected display").unwrap(),
    );
    assert_eq!(
        tessera_backend::resolve_rule_monitor(&missing.monitor, &keys),
        tessera_backend::RuleMonitorResolution::Disconnected
    );
}
