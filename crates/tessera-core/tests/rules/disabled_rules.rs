// SPDX-License-Identifier: GPL-3.0-or-later
//! A disabled rule is kept but never applied to a window that opens.

use crate::rules::windows::window_on;

use crate::rules::seams::*;

use tessera_core::geometry::Rect;
use tessera_core::model::{ApplicationIdentity, OutputId, WindowRole, WorkspaceId};
use tessera_core::observed::Window;
use tessera_core::rules::{FloatReason, WindowRule, WindowRuleSet, WorkspaceRule, should_float};

fn classed_window(class: &str) -> Window {
    let mut w = window_on(1, OutputId::new(0), WorkspaceId::new(0));
    w.observed.frame = Some(Rect::new(0, 0, 900, 700).unwrap());
    w.observed.identity.class = class.into();
    w.observed.identity.instance = class.into();
    w.observed.client = Rect::new(0, 0, 900, 700);
    w
}

fn floating(rules: Vec<WindowRule>) -> WindowRuleSet {
    WindowRuleSet {
        floating_rules: rules,
        float_small_windows: false,
        ..WindowRuleSet::default()
    }
}

#[test]
fn an_enabled_floating_rule_floats_a_new_window() {
    let rules = floating(vec![WindowRule::new("Calculator")]);
    assert_eq!(
        should_float(&classed_window("Calculator"), &rules),
        FloatReason::ConfiguredFloating
    );
}

#[test]
fn a_disabled_floating_rule_is_not_applied_to_a_new_window() {
    let rules = floating(vec![WindowRule::new("Calculator").with_enabled(false)]);
    assert_eq!(
        should_float(&classed_window("Calculator"), &rules),
        FloatReason::NotFloating
    );
    let identity = ApplicationIdentity {
        wm_class: Some("Calculator".into()),
        ..ApplicationIdentity::new()
    };
    assert!(!rules.matches_identity(&identity, WindowRole::Normal, None));
}

#[test]
fn a_disabled_rule_does_not_shadow_a_later_enabled_one() {
    let rules = floating(vec![
        WindowRule::with_titles("Calculator", ["Scientific"]).with_enabled(false),
        WindowRule::new("Calculator"),
    ]);
    assert_eq!(
        should_float(&classed_window("Calculator"), &rules),
        FloatReason::ConfiguredFloating
    );
}

#[test]
fn a_disabled_workspace_rule_is_not_applied_to_a_new_window() {
    let mut disabled = WorkspaceRule::new("Editor", 3);
    disabled.enabled = false;
    let rules = WindowRuleSet {
        workspace_rules: vec![disabled.clone()],
        ..WindowRuleSet::default()
    };
    assert_eq!(workspace_for(&classed_window("Editor"), &rules, None), None);

    let mut enabled = disabled;
    enabled.enabled = true;
    let rules = WindowRuleSet {
        workspace_rules: vec![enabled],
        ..WindowRuleSet::default()
    };
    assert_eq!(
        workspace_for(&classed_window("Editor"), &rules, None),
        Some(WorkspaceId::new(3))
    );
}

#[test]
fn a_disabled_workspace_rule_lets_the_next_rule_decide() {
    let mut first = WorkspaceRule::new("Editor", 1);
    first.enabled = false;
    let rules = WindowRuleSet {
        workspace_rules: vec![first, WorkspaceRule::new("Editor", 2)],
        ..WindowRuleSet::default()
    };
    assert_eq!(
        workspace_for(&classed_window("Editor"), &rules, None),
        Some(WorkspaceId::new(2))
    );
}

#[test]
fn normalizing_keeps_the_switch() {
    let mut off = WorkspaceRule::new("Editor", 1);
    off.enabled = false;
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::new("Calculator").with_enabled(false)],
        workspace_rules: vec![off],
        ..WindowRuleSet::default()
    }
    .normalize();
    assert!(!rules.floating_rules[0].enabled);
    assert!(!rules.workspace_rules[0].enabled);
}
