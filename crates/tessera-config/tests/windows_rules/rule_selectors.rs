// SPDX-License-Identifier: GPL-3.0-or-later
//! Window-rule selectors read from configuration: legacy `id` entries, distinct identity
//! fields, presentation-only display names, and invalid selectors that stay inactive on disk.

use std::fs;
use std::path::PathBuf;

use tessera_config::{load_config, save_config};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{
    ApplicationIdentity, IdentityField, OutputId, RuleSelector, WindowRole, WorkspaceId,
};
use tessera_core::observed::Window;
use tessera_core::rules::{FloatReason, WindowRule, WindowRuleSet, should_float};

/// The config path, and the directory that holds it for as long as the value lives.
struct TempConfigFile(PathBuf, #[allow(dead_code)] tempfile::TempDir);

impl TempConfigFile {
    fn new(suffix: &str) -> Self {
        let dir = tempfile::tempdir().expect("failed to create temporary directory");
        Self(dir.path().join(format!("{suffix}.yaml")), dir)
    }

    fn write(&self, contents: &str) {
        fs::write(&self.0, contents).expect("failed to write temporary config fixture");
    }

    fn read(&self) -> String {
        fs::read_to_string(&self.0).expect("failed to read temporary config fixture")
    }
}

fn make_window(instance: &str, class: &str) -> Window {
    let mut w = Window::new(WindowId::new(1), OutputId::new(1), WorkspaceId::new(0));
    w.observed.identity.instance = instance.into();
    w.observed.identity.class = class.into();
    w.observed.client = Rect::new(0, 0, 800, 600);
    w
}

// ---------------------------------------------------------------------------
// §3.7 Fixture 1: Legacy `id`-only config matches wm_instance OR wm_class,
// does not match bundle/executable/display_name, and saves without rewrite.
// ---------------------------------------------------------------------------
#[test]
fn test_legacy_id_rule_matches_instance_or_class_and_preserves_yaml_shape_on_save() {
    let file = TempConfigFile::new("legacy-id");
    let initial_yaml = r#"# Legacy window rules config fixture
floating-is-blacklist: true
floating:
  - id: Gimp*
    window-titles: ["Preferences"]
  - id: Calculator-Instance
  - bare-legacy-string
"#;
    file.write(initial_yaml);

    let (mut config, diagnostics) = load_config(&file.0).expect("load legacy config");
    assert!(
        diagnostics.is_empty(),
        "legacy id config must load without diagnostics: {diagnostics:?}"
    );

    let rule_set = config.rule_set();

    // 1. Instance-only match
    let win_instance = make_window("Calculator-Instance", "UnrelatedClass");
    assert_eq!(
        should_float(&win_instance, &rule_set),
        FloatReason::ConfiguredFloating,
        "legacy id must match wm_instance"
    );

    // 2. Class-only match
    let win_class = make_window("unrelated-instance", "Calculator-Instance");
    assert_eq!(
        should_float(&win_class, &rule_set),
        FloatReason::ConfiguredFloating,
        "legacy id must match wm_class"
    );

    // 3. Neither matches
    let win_unrelated = make_window("other-instance", "OtherClass");
    assert_eq!(
        should_float(&win_unrelated, &rule_set),
        FloatReason::NotFloating,
        "unrelated instance/class must not float"
    );

    // 4. Case-insensitivity for legacy id glob matching
    let win_case = make_window("calculator-instance", "other");
    assert_eq!(
        should_float(&win_case, &rule_set),
        FloatReason::ConfiguredFloating,
        "legacy id glob matching is case-insensitive"
    );

    // 5. Bare string legacy entry in floating list
    let win_bare = make_window("bare-legacy-string", "other");
    assert_eq!(
        should_float(&win_bare, &rule_set),
        FloatReason::ConfiguredFloating
    );

    // 6. Save unrelated preferences: verify YAML retains legacy syntax (no rewrite to match/field)
    config.floating_is_blacklist = false;
    save_config(&file.0, &config).expect("save config after preference change");

    let saved = file.read();
    assert!(
        saved.contains("id: Gimp*"),
        "legacy id must remain id, not rewritten: {saved}"
    );
    assert!(
        saved.contains("id: Calculator-Instance"),
        "legacy id must remain id, not rewritten: {saved}"
    );
    assert!(
        !saved.contains("field:"),
        "legacy id must NOT be rewritten to match with field: {saved}"
    );
}

// ---------------------------------------------------------------------------
// §3.7 Fixture 2: bundle_id-only selector, same pattern text across distinct fields,
// and missing candidate field never matching.
// ---------------------------------------------------------------------------
#[test]
fn test_bundle_id_and_distinct_fields_with_same_pattern_never_cross_match() {
    let file = TempConfigFile::new("distinct-fields");
    let yaml = r#"floating-is-blacklist: false
floating:
  - bundle_id: org.example.TargetApp
  - identity:
      wm_class: "target-pattern"
  - identity:
      process_name: "target-pattern"
  - app_id: "target-pattern"
"#;
    file.write(yaml);

    let (config, diagnostics) = load_config(&file.0).expect("load distinct fields config");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let rules = config.rule_set().floating_rules;
    assert_eq!(rules.len(), 4);

    let bundle_rule = &rules[0];
    let wm_class_rule = &rules[1];
    let process_name_rule = &rules[2];
    let app_id_rule = &rules[3];

    // 1. BundleId matches only bundle_id
    let identity_bundle = ApplicationIdentity::new().with_bundle_id("org.example.TargetApp");
    assert!(bundle_rule.matches(&identity_bundle, WindowRole::Normal, None));

    // Same text in wm_class does NOT match bundle_id selector
    let identity_wrong_field = ApplicationIdentity::new().with_wm_class("org.example.TargetApp");
    assert!(
        !bundle_rule.matches(&identity_wrong_field, WindowRole::Normal, None),
        "bundle_id selector must not match wm_class even if text is identical"
    );

    // 2. Distinct fields with identical pattern text "target-pattern"
    let wm_class_target = ApplicationIdentity::new().with_wm_class("target-pattern");
    let process_target = ApplicationIdentity::new().with_process_name("target-pattern");
    let app_id_target = ApplicationIdentity::new().with_app_id("target-pattern");
    let bundle_target = ApplicationIdentity::new().with_bundle_id("target-pattern");

    assert!(wm_class_rule.matches(&wm_class_target, WindowRole::Normal, None));
    assert!(process_name_rule.matches(&process_target, WindowRole::Normal, None));
    assert!(app_id_rule.matches(&app_id_target, WindowRole::Normal, None));

    // Target-pattern in bundle_id does not match rules for wm_class, process_name, or app_id
    assert!(!wm_class_rule.matches(&bundle_target, WindowRole::Normal, None));
    assert!(!process_name_rule.matches(&bundle_target, WindowRole::Normal, None));
    assert!(!app_id_rule.matches(&bundle_target, WindowRole::Normal, None));

    // 3. Missing field (campo ausente) never matches
    let empty_identity = ApplicationIdentity::new();
    assert!(!bundle_rule.matches(&empty_identity, WindowRole::Normal, None));
    assert!(!wm_class_rule.matches(&empty_identity, WindowRole::Normal, None));
    assert!(!process_name_rule.matches(&empty_identity, WindowRole::Normal, None));
    assert!(!app_id_rule.matches(&empty_identity, WindowRole::Normal, None));

    // 4. Literal case sensitivity on new selectors (glob-match without lowercase conversion)
    let uppercase_target = ApplicationIdentity::new().with_wm_class("TARGET-PATTERN");
    assert!(
        !wm_class_rule.matches(&uppercase_target, WindowRole::Normal, None),
        "new selectors compare literally via glob-match without case normalization"
    );
}

// ---------------------------------------------------------------------------
// §3.7 Fixture 3: display_name is presentation-only and never implicitly matched.
// ---------------------------------------------------------------------------
#[test]
fn test_display_name_is_presentation_only_and_never_implicitly_matched() {
    let file = TempConfigFile::new("display-name");
    let yaml = r#"floating-is-blacklist: true
floating:
  - id: Calculator-Instance
  - bundle_id: org.example.Calculator
"#;
    file.write(yaml);

    let (config, diagnostics) = load_config(&file.0).expect("load config");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let rule_set = config.rule_set();

    // A window whose display_name / title is "Calculator-Instance" or "org.example.Calculator",
    // but whose wm_instance and wm_class are unrelated, must NEVER match.
    let window_with_display_name_in_title = make_window("unrelated-app", "unrelated-class");

    // Title parameter simulates the window's visible/display title
    assert_eq!(
        tessera_core::rules::should_float_with_title(
            &window_with_display_name_in_title,
            &rule_set,
            Some("Calculator-Instance")
        ),
        FloatReason::NotFloating,
        "display_name / visible title must never be matched implicitly as a rule key"
    );
    assert_eq!(
        tessera_core::rules::should_float_with_title(
            &window_with_display_name_in_title,
            &rule_set,
            Some("org.example.Calculator")
        ),
        FloatReason::NotFloating,
        "display_name / visible title must never be matched implicitly as bundle_id"
    );

    // Workspace assignment rules also must not match display_name
    let mut ws_rule_set = WindowRuleSet::default();
    ws_rule_set
        .workspace_rules
        .push(tessera_core::rules::WorkspaceRule {
            enabled: true,
            id: "Calculator-Instance".to_owned(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(2),
            ),
            scope: None,
            window_titles: Vec::new(),
        });
    assert_eq!(
        tessera_core::rules::workspace_ref_for(
            &window_with_display_name_in_title,
            &ws_rule_set,
            Some("Calculator-Instance")
        ),
        None,
        "workspace rules must not match window display title implicitly"
    );
}

// ---------------------------------------------------------------------------
// §3.7 Fixture 4: Invalid selector, unknown keys, and simultaneous id + selector
// emit diagnostics, stay inactive, and are preserved on disk.
// ---------------------------------------------------------------------------
#[test]
fn test_invalid_selector_and_simultaneous_id_emits_diagnostics_stays_inactive_and_persists() {
    let file = TempConfigFile::new("diagnostics-and-preservation");
    // YAML containing:
    // 1. A valid rule (Gimp)
    // 2. An invalid selector with unknown/typo key alongside a valid one
    // 3. An unsupported custom extension key
    let yaml = r#"floating-is-blacklist: true
floating:
  - id: Gimp
  - id:
      wm_class: valid_app
      wm_clas: typo_selector
      role: dialog
    custom-extension-rule: { preserve_me: [1, 2, 3] }
"#;
    file.write(yaml);

    let (mut config, diagnostics) =
        load_config(&file.0).expect("load config with invalid selector");

    // Diagnostics must be produced for the typo/unsupported key
    assert!(
        !diagnostics.is_empty(),
        "diagnostics must be emitted for invalid selector / unknown keys"
    );
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == "error-config-unsupported-key"),
        "expected error-config-unsupported-key diagnostic: {diagnostics:?}"
    );

    // Rule activity: The invalid rule must be inactive, but the valid rule (Gimp) must work!
    let rule_set = config.rule_set();
    let gimp_win = make_window("gimp", "Gimp");
    assert_eq!(
        should_float(&gimp_win, &rule_set),
        FloatReason::ConfiguredFloating,
        "valid rule in same config must remain active"
    );

    let typo_win = make_window("typo_selector", "typo_selector");
    assert_eq!(
        should_float(&typo_win, &rule_set),
        FloatReason::NotFloating,
        "invalid selector rule must remain inactive"
    );

    // Simultaneous id and selector invariance:
    // Core WindowRule with BOTH id and selector is inactive by invariant (rule_matches returns false).
    let simultaneous_rule = WindowRule {
        enabled: true,
        id: "ConflictingApp".to_owned(),
        window_titles: Vec::new(),
        selector: Some(RuleSelector::new(
            IdentityField::BundleId,
            "org.conflicting.App",
        )),
        role: None,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    };
    let mut conflict_rule_set = WindowRuleSet::default();
    conflict_rule_set.floating_rules.push(simultaneous_rule);

    let conflict_win = make_window("ConflictingApp", "ConflictingApp");
    assert_eq!(
        should_float(&conflict_win, &conflict_rule_set),
        FloatReason::NotFloating,
        "rule with simultaneous id and selector must remain inactive"
    );

    // Non-destructive persistence:
    // Modifying unrelated configuration and saving MUST preserve the invalid rule and unknown keys!
    config.small_window_size = 420;
    save_config(&file.0, &config).expect("save config must not fail on invalid rules");

    let saved = file.read();
    assert!(
        saved.contains("wm_clas: typo_selector"),
        "invalid selector must be preserved on disk: {saved}"
    );
    assert!(
        saved.contains("custom-extension-rule:"),
        "unknown extension key must be preserved on disk: {saved}"
    );
    assert!(
        saved.contains("preserve_me:"),
        "nested unknown structure must be preserved on disk: {saved}"
    );
    assert!(
        saved.contains("small-window-size: 420"),
        "modified setting must be updated: {saved}"
    );

    // Reloading after save must also succeed and retain the rules
    let (reloaded_config, reloaded_diags) = load_config(&file.0).expect("reload must succeed");
    assert!(
        reloaded_diags
            .iter()
            .any(|d| d.code == "error-config-unsupported-key"),
        "reloaded diagnostics must still report unsupported keys: {reloaded_diags:?}"
    );
    assert_eq!(
        reloaded_config.small_window_size, 420,
        "saved setting preserved"
    );
}
