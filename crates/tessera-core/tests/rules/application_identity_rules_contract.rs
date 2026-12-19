// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::model::{
    ApplicationIdentity, IdentityField, OutputId, RuleSelector, WindowRole, WorkspaceId,
};
use tessera_core::rules::{
    FloatReason, WindowRule, WindowRuleSet, WorkspaceRule, application_id_matches, should_float,
    workspace_ref_for,
};

use super::windows::window_on;

#[test]
fn rule_selector_any_field_matches_any_present_identity_field() {
    // A selector consults every field that is present, and it compares bytes
    // and case literally (§3.7).
    let rule = WindowRule::with_selector(RuleSelector::new(IdentityField::Any, "*terminal*"));

    let wm_class_app = ApplicationIdentity::from_wm_class("xfce4-terminal");
    let bundle_app = ApplicationIdentity::new().with_bundle_id("com.example.terminal");
    let process_app = ApplicationIdentity::new().with_process_name("gnome-terminal-server");
    let aumid_app = ApplicationIdentity::new().with_app_user_model_id("com.example.terminal.aumid");
    let browser = ApplicationIdentity::new().with_process_name("firefox");
    let empty = ApplicationIdentity::new();

    assert!(rule.matches(&wm_class_app, WindowRole::Normal, None));
    assert!(rule.matches(&bundle_app, WindowRole::Normal, None));
    assert!(rule.matches(&process_app, WindowRole::Normal, None));
    assert!(rule.matches(&aumid_app, WindowRole::Normal, None));
    assert!(!rule.matches(&browser, WindowRole::Normal, None));
    assert!(!rule.matches(&empty, WindowRole::Normal, None));

    // The comparison is literal: the same pattern does not match a value whose
    // case differs. The legacy `id` keeps its case-insensitive comparison,
    // because the casing of `WM_CLASS` is application-defined.
    let differently_cased = ApplicationIdentity::new().with_bundle_id("com.example.Terminal");
    assert!(
        !rule.matches(&differently_cased, WindowRole::Normal, None),
        "a selector compares bytes and case literally"
    );
}

#[test]
fn application_identity_matches_any_field_directly() {
    let app = ApplicationIdentity::new()
        .with_wm_class("code")
        .with_bundle_id("com.microsoft.VSCode");

    assert!(app.matches_any_field("code"));
    assert!(app.matches_any_field("com.microsoft.*"));
    assert!(!app.matches_any_field("sublime"));
}

#[test]
fn application_identity_matches_identity_any_present_field() {
    let app = ApplicationIdentity::new()
        .with_wm_class("gimp")
        .with_bundle_id("org.gimp.GIMP");

    let selector_matching_wm = ApplicationIdentity::from_wm_class("gimp");
    let selector_matching_bundle = ApplicationIdentity::new().with_bundle_id("org.gimp.*");
    let selector_matching_none = ApplicationIdentity::new().with_process_name("photoshop");

    assert!(app.matches_identity(&selector_matching_wm));
    assert!(app.matches_identity(&selector_matching_bundle));
    assert!(!app.matches_identity(&selector_matching_none));
}

#[test]
fn legacy_window_rule_matches_wm_class_only() {
    let legacy_rule = WindowRule::new("org.xfce.Terminal");

    let wm_class_match = ApplicationIdentity::from_wm_class("org.xfce.Terminal");
    let bundle_only = ApplicationIdentity::new().with_bundle_id("org.xfce.Terminal");
    let proc_only = ApplicationIdentity::new().with_process_name("org.xfce.Terminal");

    assert!(legacy_rule.matches(&wm_class_match, WindowRole::Normal, None));
    assert!(!legacy_rule.matches(&bundle_only, WindowRole::Normal, None));
    assert!(!legacy_rule.matches(&proc_only, WindowRole::Normal, None));
}

#[test]
fn rule_set_should_float_identity_with_any_field_selector() {
    let rule_set = WindowRuleSet {
        floating_rules: vec![WindowRule::with_selector(RuleSelector::new(
            IdentityField::Any,
            "*dialog*",
        ))],
        floating_is_blacklist: true,
        ..Default::default()
    };

    let dialog_proc = ApplicationIdentity::new().with_process_name("auth-dialog");
    let normal_proc = ApplicationIdentity::new().with_process_name("terminal");

    assert_eq!(
        rule_set.should_float_identity(&dialog_proc, WindowRole::Normal, None),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        rule_set.should_float_identity(&normal_proc, WindowRole::Normal, None),
        FloatReason::NotFloating
    );
}

#[test]
fn application_id_matching_requires_an_exact_identity() {
    let expected = "org.example.Tessera";

    assert!(application_id_matches(Some(expected), expected));
    for other in [
        None,
        Some(""),
        Some("org.example.tessera"),
        Some("org.example.Tessera.desktop"),
    ] {
        assert!(!application_id_matches(other, expected), "{other:?}");
    }
}

#[test]
fn the_normalized_rules_decide_the_same() {
    let rules = WindowRuleSet {
        floating_rules: vec![
            WindowRule::with_titles("Editor*", ["^Main$"]),
            WindowRule::with_selector(RuleSelector::new(IdentityField::WmClass, "Terminal*")),
        ],
        workspace_rules: vec![WorkspaceRule::new("Editor*", 2)],
        ..WindowRuleSet::default()
    };
    let normalized = rules.normalize();
    let mut editor = window_on(1, OutputId::new(1), WorkspaceId::new(0));
    editor.observed.identity.instance = "editor".into();
    editor.observed.identity.class = "EditorApp".into();

    assert_eq!(
        should_float(&editor, &rules),
        should_float(&editor, &normalized),
        "the floating decision is the same"
    );
    assert_eq!(
        workspace_ref_for(&editor, &rules, Some("Main")),
        workspace_ref_for(&editor, &normalized, Some("Main")),
        "the workspace assignment is the same"
    );
    assert_eq!(
        normalized.floating_rules[0].id, "editor*",
        "the glob patterns are lowercased"
    );
    assert_eq!(
        normalized.floating_rules[1]
            .selector
            .as_ref()
            .map(|selector| selector.pattern.as_str()),
        Some("Terminal*"),
        "the identity selector keeps its case"
    );
}

/// The configured list is evaluated before the role verdicts.
#[test]
fn the_identity_evaluator_follows_the_documented_order() {
    let rules = WindowRuleSet::default();
    let listed = ApplicationIdentity::new().with_wm_class("tessera");
    let unlisted = ApplicationIdentity::new().with_wm_class("other");

    assert_eq!(
        rules.should_float_identity(&listed, WindowRole::Dialog, None),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        rules.should_float_identity(&unlisted, WindowRole::Dialog, None),
        FloatReason::Transient
    );
    assert_eq!(
        rules.should_float_identity(&unlisted, WindowRole::Modal, None),
        FloatReason::Modal
    );

    let role_rule = WindowRuleSet {
        floating_rules: vec![WindowRule::new("gimp").with_role(WindowRole::Dialog)],
        ..WindowRuleSet::default()
    };
    let gimp = ApplicationIdentity::new().with_wm_class("gimp");
    assert_eq!(
        role_rule.should_float_identity(&gimp, WindowRole::Dialog, None),
        FloatReason::ConfiguredFloating
    );
}
