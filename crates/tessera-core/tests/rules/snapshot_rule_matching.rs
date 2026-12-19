// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::layout::WindowId;
use tessera_core::model::{IdentityField, RuleSelector, WindowRole};
use tessera_core::observed::Window;
use tessera_core::observed::{Observed, ParentRelation};
use tessera_core::rules::{
    APP_FLOATING_CLASSES, FloatReason, UnmanagedReason, WindowRule, WindowRuleSet, WindowVerdict,
    WorkspaceRule, matching_window_rule, should_float, should_float_with_title, workspace_ref_for,
};
use tessera_core::window_limit::SMALL_WINDOW_SIZE_DEFAULT;

fn window(instance: &str, class: &str) -> Window {
    let mut window = super::windows::window(1);
    window.observed.identity.instance = instance.into();
    window.observed.identity.class = class.into();
    window
}

fn rule_set(floating_rules: impl Into<Vec<WindowRule>>) -> WindowRuleSet {
    WindowRuleSet {
        floating_rules: floating_rules.into(),
        ..WindowRuleSet::default()
    }
}

// Legacy ids can match a snapshot's raw class and instance, which the identity path does not have.
fn check(
    name: &str,
    rules: &WindowRuleSet,
    window: &Window,
    title: Option<&str>,
    snapshot: bool,
    identity: bool,
) {
    let app = window.application_identity();
    let role = window.window_role();
    assert_eq!(
        matching_window_rule(window, rules, title).is_some(),
        snapshot,
        "{name}: snapshot rule"
    );
    assert_eq!(
        should_float_with_title(window, rules, title) == FloatReason::ConfiguredFloating,
        snapshot,
        "{name}: snapshot verdict"
    );
    assert_eq!(
        rules.matches_identity(&app, role, title),
        identity,
        "{name}: identity path"
    );
    if let [rule] = rules.floating_rules.as_slice() {
        assert_eq!(
            rule.matches(&app, role, title),
            identity,
            "{name}: single rule"
        );
    }
}

#[test]
fn only_managed_and_modal_windows_are_focus_candidates() {
    use UnmanagedReason::*;
    assert!(WindowVerdict::Managed.is_focus_candidate());
    assert!(WindowVerdict::Unmanaged(Modal).is_focus_candidate());
    for reason in [NonTileableType, Transient, FixedSize] {
        assert!(!WindowVerdict::Unmanaged(reason).is_focus_candidate());
    }
}

#[test]
fn a_window_on_another_space_floats_as_it_would_on_screen() {
    let on_screen = window("editor", "EditorApp");
    let mut away = on_screen.clone();
    away.observed.off_space = Observed::Known(true);
    let rules = WindowRuleSet::default();
    assert_eq!(
        should_float(&away, &rules),
        should_float(&on_screen, &rules)
    );
    assert_ne!(should_float(&away, &rules), FloatReason::Minimized);
}

#[test]
fn a_macos_window_matches_by_bundle_id_executable_or_localized_name() {
    let mut window = window("Calculator", "com.apple.calculator");
    window.observed.identity.executable = "Calculator".into();
    window.observed.identity.app_names =
        std::sync::Arc::from([std::sync::Arc::from("Calculadora")]);
    window.observed.identity.class_field = IdentityField::BundleId;
    let floats = |name| should_float(&window, &rule_set([WindowRule::new(name)])).floats();
    for name in ["Calculator", "calculadora", "com.apple.calculator", "Calc*"] {
        assert!(floats(name), "a rule names it as {name}");
    }
    assert!(
        !floats("Safari"),
        "another application's name does not match"
    );
    let identity = window.application_identity();
    assert_eq!(identity.process_name.as_deref(), Some("Calculator"));
    assert_eq!(identity.bundle_id.as_deref(), Some("com.apple.calculator"));
}

#[test]
fn the_legacy_id_matches_the_class_on_both_paths_and_the_instance_only_on_the_snapshot() {
    let w = window("inst", "Cls");
    let by = |id| rule_set([WindowRule::new(id)]);
    check("class", &by("cls"), &w, None, true, true);
    check("class glob", &by("c*"), &w, None, true, true);
    check("instance", &by("inst"), &w, None, true, false);
    check("unrelated", &by("other"), &w, None, false, false);
    let mut wayland = window("inst", "Cls");
    wayland.observed.identity.class_field = IdentityField::AppId;
    check("class as app id", &by("cls"), &wayland, None, true, true);
    check("empty class", &by("*"), &window("", ""), None, true, false);
}

#[test]
fn a_selector_matches_the_field_the_class_is_reported_as() {
    let fields = [
        IdentityField::WmClass,
        IdentityField::BundleId,
        IdentityField::ProcessName,
        IdentityField::AppUserModelId,
        IdentityField::AppId,
        IdentityField::Any,
    ];
    for window_field in fields {
        let mut w = window("inst", "Cls");
        w.observed.identity.class_field = window_field;
        let reported = if window_field == IdentityField::Any {
            IdentityField::WmClass
        } else {
            window_field
        };
        for selector_field in fields {
            let name = format!("window {window_field:?}, selector {selector_field:?}");
            let expected = selector_field == IdentityField::Any || selector_field == reported;
            let by = |pattern| {
                rule_set([WindowRule::with_selector(RuleSelector::new(
                    selector_field,
                    pattern,
                ))])
            };
            check(&name, &by("Cls"), &w, None, expected, expected);
            check(
                &format!("instance, {name}"),
                &by("inst"),
                &w,
                None,
                false,
                false,
            );
        }
    }
}

#[test]
fn an_id_and_a_selector_together_are_ambiguous_and_name_nothing() {
    let both = WindowRule {
        id: "cls".into(),
        selector: Some(RuleSelector::new(IdentityField::WmClass, "Cls")),
        ..WindowRule::new("")
    };
    assert!(both.is_ambiguous());
    let w = window("inst", "Cls");
    check(
        "conflict",
        &rule_set([both.clone()]),
        &w,
        None,
        false,
        false,
    );
    check(
        "conflict, next rule",
        &rule_set([both, WindowRule::new("cls")]),
        &w,
        None,
        true,
        true,
    );
}

#[test]
fn the_default_rule_set_floats_the_applications_own_classes() {
    let rules = WindowRuleSet::default();
    assert_eq!(
        rules
            .floating_rules
            .iter()
            .map(|rule| rule.id.as_str())
            .collect::<Vec<_>>(),
        APP_FLOATING_CLASSES
    );
    assert_eq!(rules.small_window_size, SMALL_WINDOW_SIZE_DEFAULT);
}

#[test]
fn a_title_filter_is_part_of_the_decision_and_stops_the_legacy_list() {
    let w = window("inst", "Cls");
    let titled = WindowRule::with_titles("cls", ["^Main$"]);
    let selector_titled =
        WindowRule::with_selector(RuleSelector::new(IdentityField::WmClass, "Cls"))
            .with_title_patterns(["^Main$"]);
    for (name, rule) in [
        ("title", titled.clone()),
        ("selector title", selector_titled),
    ] {
        let rules = rule_set([rule]);
        check(name, &rules, &w, Some("Main"), true, true);
        check(name, &rules, &w, Some("Other"), false, false);
        if name == "title" {
            check(name, &rules, &w, None, false, false);
        }
    }
    let class = WindowRule::new("cls");
    check(
        "whole application",
        &rule_set([class.clone()]),
        &w,
        Some("Other"),
        true,
        true,
    );
    check(
        "title miss, next rule",
        &rule_set([titled, class.clone()]),
        &w,
        Some("Other"),
        false,
        false,
    );
    check(
        "list",
        &rule_set([class, WindowRule::new("")]),
        &w,
        None,
        true,
        true,
    );
    check(
        "list by instance",
        &rule_set([WindowRule::new("inst")]),
        &w,
        None,
        true,
        false,
    );
}

#[test]
fn a_role_filter_admits_the_role_and_a_role_only_rule_names_every_window() {
    let normal = window("inst", "Cls");
    let mut dialog = window("inst", "Cls");
    dialog.observed.parent = ParentRelation::Parent(WindowId::new(99));
    let mut modal = window("inst", "Cls");
    modal.observed.modal = Observed::Known(true);
    let dialog_rule = WindowRule::new("cls").with_role(WindowRole::Dialog);
    let by_class = rule_set([dialog_rule.clone()]);
    check(
        "dialog rule, normal",
        &by_class,
        &normal,
        None,
        false,
        false,
    );
    check("dialog rule, dialog", &by_class, &dialog, None, true, true);
    check("dialog rule, modal", &by_class, &modal, None, false, false);
    let role_only = rule_set([WindowRule::new("").with_role(WindowRole::Dialog)]);
    check("role only, dialog", &role_only, &dialog, None, true, true);
    check("role only, normal", &role_only, &normal, None, false, false);
    let repeated = rule_set([dialog_rule.clone(), dialog_rule.clone()]);
    check(
        "other role, repeated",
        &repeated,
        &normal,
        None,
        false,
        false,
    );
    let different_roles = rule_set([
        WindowRule::new("cls").with_role(WindowRole::Modal),
        dialog_rule,
    ]);
    check(
        "second rule admits",
        &different_roles,
        &dialog,
        None,
        true,
        true,
    );
    let titled_role =
        rule_set([WindowRule::with_titles("cls", ["^Main$"]).with_role(WindowRole::Dialog)]);
    check(
        "role and title",
        &titled_role,
        &dialog,
        Some("Main"),
        true,
        true,
    );
    check(
        "role and title miss",
        &titled_role,
        &dialog,
        Some("Other"),
        false,
        false,
    );
}

#[test]
fn a_workspace_rule_matches_the_snapshot_by_instance_class_and_title() {
    let w = window("inst", "Cls");
    let mut wayland = w.clone();
    wayland.observed.identity.class_field = IdentityField::AppId;
    let assigned = |rule: WorkspaceRule, window: &Window, title: Option<&str>| {
        let expected = rule.workspace_ref();
        let rules = WindowRuleSet {
            workspace_rules: vec![rule],
            ..WindowRuleSet::default()
        };
        workspace_ref_for(window, &rules, title) == Some(expected)
    };
    let titled = || WorkspaceRule {
        window_titles: vec!["^Main$".into()],
        ..WorkspaceRule::new("cls", 3)
    };
    assert!(assigned(WorkspaceRule::new("cls", 3), &w, None), "class");
    assert!(
        assigned(WorkspaceRule::new("inst", 3), &w, None),
        "instance"
    );
    assert!(!assigned(WorkspaceRule::new("other", 3), &w, None), "other");
    assert!(
        assigned(WorkspaceRule::new("cls", 3), &wayland, None),
        "app id class"
    );
    assert!(assigned(titled(), &w, Some("Main")), "title hit");
    assert!(!assigned(titled(), &w, Some("Other")), "title miss");
    assert!(!assigned(titled(), &w, None), "no title");
}
