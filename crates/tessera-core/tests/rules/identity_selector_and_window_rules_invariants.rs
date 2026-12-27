// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeMap;

use tessera_core::model::{
    ApplicationIdentity, IdentityField, OutputId, RuleSelector, WindowRole, WorkspaceId,
};
use tessera_core::rules::{WindowRule, WorkspaceRule};
use tessera_core::workspace::{WorkspaceRef, WorkspaceScope};

// ---------------------------------------------------------------------------
// RuleSelector: field-specific and Any matching
// ---------------------------------------------------------------------------

#[test]
fn rule_selector_matches_exact_app_id() {
    let sel = RuleSelector::new(IdentityField::AppId, "com.example.app");
    let matching = ApplicationIdentity::new().with_app_id("com.example.app");
    let wrong_value = ApplicationIdentity::new().with_app_id("com.other.app");
    let wrong_field = ApplicationIdentity::new().with_wm_class("com.example.app");
    let empty = ApplicationIdentity::new();

    assert!(sel.matches(&matching));
    assert!(!sel.matches(&wrong_value));
    assert!(!sel.matches(&wrong_field));
    assert!(!sel.matches(&empty));
}

#[test]
fn rule_selector_glob_star_matches_prefix() {
    let sel = RuleSelector::new(IdentityField::WmClass, "org.xfce.*");

    let terminal = ApplicationIdentity::new().with_wm_class("org.xfce.Terminal");
    let panel = ApplicationIdentity::new().with_wm_class("org.xfce.Panel");
    let gnome = ApplicationIdentity::new().with_wm_class("org.gnome.Terminal");
    let empty = ApplicationIdentity::new();

    assert!(sel.matches(&terminal));
    assert!(sel.matches(&panel));
    assert!(!sel.matches(&gnome));
    assert!(!sel.matches(&empty));
}

#[test]
fn rule_selector_glob_question_matches_single_char() {
    let sel = RuleSelector::new(IdentityField::WmClass, "term?nal");

    let one_char = ApplicationIdentity::new().with_wm_class("terminal"); // 'i' fills ?
    let zero_chars = ApplicationIdentity::new().with_wm_class("termnal"); // nothing for ?
    let two_chars = ApplicationIdentity::new().with_wm_class("termXYnal"); // two for ?

    assert!(sel.matches(&one_char));
    assert!(!sel.matches(&zero_chars));
    assert!(!sel.matches(&two_chars));
}

#[test]
fn rule_selector_any_field_matches_first_hit() {
    let sel = RuleSelector::new(IdentityField::Any, "firefox");

    let by_process = ApplicationIdentity::new().with_process_name("firefox");
    let by_wm_class = ApplicationIdentity::new().with_wm_class("firefox");
    let no_match = ApplicationIdentity::new().with_process_name("chrome");
    let empty = ApplicationIdentity::new();

    assert!(sel.matches(&by_process));
    assert!(sel.matches(&by_wm_class));
    assert!(!sel.matches(&no_match));
    assert!(!sel.matches(&empty));
}

// ---------------------------------------------------------------------------
// Title-restricted WindowRule: no leakage to untitled or differently titled
// ---------------------------------------------------------------------------

#[test]
fn title_restricted_rule_never_leaks_to_untitled_window() {
    // window_titles are regular expressions (unanchored unless anchored explicitly)
    let rule = WindowRule::with_titles("MyApp", ["^Report$"]);
    let identity = ApplicationIdentity::new().with_wm_class("MyApp");

    assert!(rule.matches(&identity, WindowRole::Normal, Some("Report")));
    // Untitled window must NOT match a title-specific rule.
    assert!(!rule.matches(&identity, WindowRole::Normal, None));
    // Different title must NOT match.
    assert!(!rule.matches(&identity, WindowRole::Normal, Some("Dashboard")));
    // Partial match (unanchored suffix) also must not match because pattern is ^Report$
    assert!(!rule.matches(&identity, WindowRole::Normal, Some("MyReport")));
}

#[test]
fn title_restricted_rule_does_not_leak_across_app() {
    let rule = WindowRule::with_titles("MyApp", ["^Report$"]);
    let other = ApplicationIdentity::new().with_wm_class("OtherApp");

    // Correct title but wrong application — must not match.
    assert!(!rule.matches(&other, WindowRole::Normal, Some("Report")));
}

// ---------------------------------------------------------------------------
// WorkspaceRef: scope isolation — same id, different scope ≠ equal
// ---------------------------------------------------------------------------

#[test]
fn workspace_ref_global_vs_per_output_no_cross_confusion() {
    let id = WorkspaceId::new(2);
    let global = WorkspaceRef::global(id);
    let per_output = WorkspaceRef::new(id, WorkspaceScope::PerOutput(OutputId::new(1)));

    assert_ne!(
        global, per_output,
        "same id in different scopes must be distinct"
    );

    // Prove they are distinct BTreeMap keys — layout memory must not conflate them.
    let mut map: BTreeMap<WorkspaceRef, &str> = BTreeMap::new();
    map.insert(global, "global");
    map.insert(per_output, "per_output");
    assert_eq!(map.len(), 2);
    assert_eq!(map[&global], "global");
    assert_eq!(map[&per_output], "per_output");
}

// ---------------------------------------------------------------------------
// WorkspaceRule → WorkspaceRef: explicit scope is preserved
// ---------------------------------------------------------------------------

#[test]
fn workspace_rule_ref_uses_explicit_scope() {
    let output = OutputId::new(2);
    let rule = WorkspaceRule::scoped("some.app", 3, WorkspaceScope::PerOutput(output));
    let reference = rule.workspace_ref().expect("named workspace");

    assert_eq!(reference.id(), WorkspaceId::new(3));
    assert_eq!(reference.scope(), WorkspaceScope::PerOutput(output));
}

#[test]
fn workspace_rule_default_scope_is_global() {
    let rule = WorkspaceRule::new("some.app", 5);
    let reference = rule.workspace_ref().expect("named workspace");

    assert_eq!(reference.id(), WorkspaceId::new(5));
    assert_eq!(reference.scope(), WorkspaceScope::Global);
}

#[test]
fn legacy_workspace_id_conversion_remains_global() {
    let id = WorkspaceId::new(2);
    let reference = tessera_core::WorkspaceRef::from(id);
    assert_eq!(reference.id(), id);
    assert_eq!(reference.scope(), WorkspaceScope::Global);
}
