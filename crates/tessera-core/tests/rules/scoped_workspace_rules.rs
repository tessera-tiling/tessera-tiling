// SPDX-License-Identifier: GPL-3.0-or-later
use crate::rules::seams::*;

use crate::rules::windows::window_on;

use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{DisplayId, OutputId, WorkspaceId};
use tessera_core::observed::Window;
use tessera_core::rules::{
    RuleDestination, StableMonitor, WindowRuleSet, WorkspaceRule, workspace_destination_for,
    workspace_ref_for,
};
use tessera_core::workspace::{WorkspaceRef, WorkspaceScope};

fn window_with_identity(id: u64, output: u32, instance: &str, class: &str) -> Window {
    let mut w = window_on(id, OutputId::new(output), WorkspaceId::new(0));
    w.observed.frame = Some(Rect::new(0, 0, 800, 600).unwrap());
    w.observed.identity.instance = instance.into();
    w.observed.identity.class = class.into();
    w
}
#[test]
fn current_workspace_and_any_monitor_is_not_an_effect() {
    use tessera_core::rules::{DestinationMonitor, DestinationWorkspace, RuleDestination};

    let destination = RuleDestination {
        workspace: DestinationWorkspace::Current,
        monitor: DestinationMonitor::Any,
    };
    assert!(!destination.has_effect());
}

#[test]
fn current_workspace_with_stable_monitor_is_an_effect() {
    use tessera_core::rules::{
        DestinationMonitor, DestinationWorkspace, RuleDestination, StableMonitor,
    };

    let monitor = StableMonitor::new("monitor-example-stable-key", "DELL U2720Q")
        .expect("nonempty monitor identity and name");
    let destination = RuleDestination {
        workspace: DestinationWorkspace::Current,
        monitor: DestinationMonitor::Stable(monitor),
    };
    assert!(destination.has_effect());
}

#[test]
fn named_workspace_with_any_monitor_is_an_effect() {
    use tessera_core::rules::{DestinationMonitor, DestinationWorkspace, RuleDestination};

    let destination = RuleDestination {
        workspace: DestinationWorkspace::Named(WorkspaceId::new(2)),
        monitor: DestinationMonitor::Any,
    };
    assert!(destination.has_effect());
}

#[test]
fn monitor_identity_rejects_blank_fields_and_redacts_its_key_from_debug() {
    use tessera_core::rules::StableMonitor;

    assert!(StableMonitor::new(" ", "Display").is_none());
    assert!(StableMonitor::new("monitor-key", " ").is_none());
    let monitor = StableMonitor::new("monitor-secret-serial", "Display").unwrap();
    assert_eq!(monitor.key(), "monitor-secret-serial");
    assert_eq!(monitor.name(), "Display");
    assert!(!format!("{monitor:?}").contains("monitor-secret-serial"));
}

#[test]
fn default_workspace_rule_assigns_global_workspace_ref() {
    let rules = WindowRuleSet {
        workspace_rules: vec![WorkspaceRule::new("editor*", 3)],
        ..WindowRuleSet::default()
    };
    let win = window_with_identity(1, 0, "editor", "EditorApp");

    let resolved = workspace_ref_for(&win, &rules, None);
    assert_eq!(resolved, Some(WorkspaceRef::global(WorkspaceId::new(3))));
    assert_eq!(workspace_for(&win, &rules, None), Some(WorkspaceId::new(3)));
}

#[test]
fn scoped_per_output_workspace_rule_only_matches_target_output() {
    let output1 = OutputId::new(1);
    let output2 = OutputId::new(2);

    let rules = WindowRuleSet {
        workspace_rules: vec![
            WorkspaceRule::scoped("terminal", 2, WorkspaceScope::PerOutput(output1)),
            WorkspaceRule::scoped("terminal", 4, WorkspaceScope::PerOutput(output2)),
        ],
        ..WindowRuleSet::default()
    };

    let win_on_out1 = window_with_identity(1, 1, "terminal", "Terminal");
    let win_on_out2 = window_with_identity(2, 2, "terminal", "Terminal");
    let win_on_out0 = window_with_identity(3, 0, "terminal", "Terminal");

    assert_eq!(
        workspace_ref_for(&win_on_out1, &rules, None),
        Some(WorkspaceRef::new(
            WorkspaceId::new(2),
            WorkspaceScope::PerOutput(output1)
        ))
    );
    assert_eq!(
        workspace_ref_for(&win_on_out2, &rules, None),
        Some(WorkspaceRef::new(
            WorkspaceId::new(4),
            WorkspaceScope::PerOutput(output2)
        ))
    );
    // Output 0 does not match either rule
    assert_eq!(workspace_ref_for(&win_on_out0, &rules, None), None);
}

#[test]
fn scoped_per_display_workspace_rule_preserves_display_scope() {
    let display = DisplayId::new(5);
    let rules = WindowRuleSet {
        workspace_rules: vec![WorkspaceRule::scoped(
            "browser",
            1,
            WorkspaceScope::PerDisplay(display),
        )],
        ..WindowRuleSet::default()
    };

    let win = window_with_identity(1, 0, "browser", "Browser");
    let resolved = workspace_ref_for(&win, &rules, None);

    assert_eq!(
        resolved,
        Some(WorkspaceRef::new(
            WorkspaceId::new(1),
            WorkspaceScope::PerDisplay(display)
        ))
    );
    assert_eq!(workspace_for(&win, &rules, None), Some(WorkspaceId::new(1)));
}

#[test]
fn current_workspace_destination_keeps_the_monitor_choice_without_a_workspace_ref() {
    let destination = RuleDestination::current_on(
        StableMonitor::new("stable-key", "Display").expect("valid monitor"),
    );
    let rules = WindowRuleSet {
        workspace_rules: vec![WorkspaceRule::with_destination(
            "editor",
            destination.clone(),
        )],
        ..WindowRuleSet::default()
    };
    let window = window_with_identity(1, 0, "editor", "EditorApp");

    assert_eq!(
        workspace_destination_for(&window, &rules, None),
        Some(destination)
    );
    assert_eq!(workspace_ref_for(&window, &rules, None), None);
}

#[test]
fn current_workspace_and_any_monitor_are_skipped_as_a_noop() {
    let rules = WindowRuleSet {
        workspace_rules: vec![
            WorkspaceRule::with_destination("editor", RuleDestination::current()),
            WorkspaceRule::new("editor", 3),
        ],
        ..WindowRuleSet::default()
    };
    let window = window_with_identity(1, 0, "editor", "EditorApp");

    assert_eq!(
        workspace_ref_for(&window, &rules, None),
        Some(WorkspaceRef::global(WorkspaceId::new(3)))
    );
}

#[test]
fn scoped_rule_with_title_filter_refines_scoped_match() {
    let output = OutputId::new(1);
    let rules = WindowRuleSet {
        workspace_rules: vec![WorkspaceRule {
            enabled: true,
            id: "code".into(),
            window_titles: vec!["^Project:.*".into()],
            destination: RuleDestination::named(WorkspaceId::new(5)),
            scope: Some(WorkspaceScope::PerOutput(output)),
        }],
        ..WindowRuleSet::default()
    };

    let win = window_with_identity(1, 1, "code", "Code");
    assert_eq!(
        workspace_ref_for(&win, &rules, Some("Project: Rust")),
        Some(WorkspaceRef::new(
            WorkspaceId::new(5),
            WorkspaceScope::PerOutput(output)
        ))
    );
    assert_eq!(workspace_ref_for(&win, &rules, Some("Welcome")), None);
}

#[test]
fn a_title_pattern_refines_an_unscoped_match() {
    let rules = WindowRuleSet {
        workspace_rules: vec![WorkspaceRule {
            enabled: true,
            id: "editor".into(),
            window_titles: vec!["Review".into()],
            destination: RuleDestination::named(WorkspaceId::new(2)),
            scope: None,
        }],
        ..WindowRuleSet::default()
    };
    let win = window_with_identity(1, 0, "editor", "EditorApp");

    assert_eq!(
        workspace_for(&win, &rules, Some("Code Review")),
        Some(WorkspaceId::new(2))
    );
    assert_eq!(workspace_for(&win, &rules, Some("Terminal")), None);
}

#[test]
fn window_snapshot_and_app_state_workspace_ref_integration() {
    let win = window_with_identity(1, 2, "editor", "Editor");
    assert_eq!(
        win.workspace_ref(WorkspaceId::new(0)),
        WorkspaceRef::global(WorkspaceId::new(0))
    );

    let mut state = tessera_core::Session::default();
    state.windows.insert(win.id(), win);

    let target_ref = WorkspaceRef::new(
        WorkspaceId::new(3),
        WorkspaceScope::PerOutput(OutputId::new(2)),
    );
    state
        .move_window_to_workspace(
            WindowId::new(1),
            target_ref.id(),
            tessera_core::observed::MoveOrigin::User,
        )
        .expect("move succeeds");

    assert_eq!(
        state.effective_membership(state.window(WindowId::new(1)).unwrap()),
        tessera_core::observed::WindowMembership::One(WorkspaceId::new(3))
    );
}

#[test]
fn every_scope_variant_matches_as_pinned() {
    let output1 = OutputId::new(1);
    let variants = [
        WorkspaceScope::Global,
        WorkspaceScope::PerOutput(output1),
        WorkspaceScope::PerDisplay(DisplayId::new(1)),
        WorkspaceScope::VisibleOnly,
        WorkspaceScope::IntegrationManaged,
        WorkspaceScope::Unavailable,
    ];
    for scope in variants {
        let rules = WindowRuleSet {
            workspace_rules: vec![WorkspaceRule::scoped("terminal", 2, scope)],
            ..WindowRuleSet::default()
        };
        let on_output1 = window_with_identity(1, 1, "terminal", "Terminal");
        let on_output0 = window_with_identity(2, 0, "terminal", "Terminal");
        let expected = WorkspaceRef::new(WorkspaceId::new(2), scope);

        // Only PerOutput narrows matching; every other scope matches all
        // outputs and carries its scope on the reference.
        assert_eq!(
            workspace_ref_for(&on_output1, &rules, None),
            Some(expected),
            "{scope:?} on the rule's output"
        );
        let other_output = if matches!(scope, WorkspaceScope::PerOutput(_)) {
            None
        } else {
            Some(expected)
        };
        assert_eq!(
            workspace_ref_for(&on_output0, &rules, None),
            other_output,
            "{scope:?} on another output"
        );
    }
}

// The title-refinement test above also covers the destination-aware rule shape.

#[test]
fn the_first_matching_rule_wins() {
    let rules = WindowRuleSet {
        workspace_rules: vec![WorkspaceRule::new("*", 1), WorkspaceRule::new("editor", 2)],
        ..WindowRuleSet::default()
    };
    let win = window_with_identity(1, 0, "editor", "EditorApp");

    assert_eq!(workspace_for(&win, &rules, None), Some(WorkspaceId::new(1)));
}

#[test]
fn a_sticky_window_is_never_assigned() {
    let rules = WindowRuleSet {
        workspace_rules: vec![WorkspaceRule::new("*", 2)],
        ..WindowRuleSet::default()
    };
    let mut win = window_with_identity(1, 0, "editor", "EditorApp");
    win.observed.membership = tessera_core::observed::WindowMembership::All;

    assert_eq!(workspace_for(&win, &rules, None), None);
}

#[test]
fn no_rule_means_no_assignment() {
    let win = window_with_identity(1, 0, "editor", "EditorApp");

    assert_eq!(workspace_for(&win, &WindowRuleSet::default(), None), None);
}
