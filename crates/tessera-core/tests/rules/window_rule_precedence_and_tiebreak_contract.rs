// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract: rule precedence, tie-breaking, skipping of unusable rules, and
//! isolation of title-scoped effects between windows of the same application.
//!
//! The core's identity vocabulary is `wm_class`, `bundle_id`, `process_name`
//! (the executable), `app_user_model_id` and `app_id` (the package-style id);
//! the X11 `WM_CLASS` instance string is carried by `WindowIdentity::instance`.
//! The only rule effects the core models are floating and workspace assignment;
//! sticky only vetoes workspace assignment.

use crate::rules::windows::window_on;
use tessera_core::observed::ParentRelation;

use crate::rules::seams::*;

use tessera_core::geometry::Rect;
use tessera_core::model::{
    ApplicationIdentity, IdentityField, OutputId, RuleSelector, WindowRole, WorkspaceId,
};
use tessera_core::observed::Window;
use tessera_core::rules::{
    FloatReason, WindowRule, WindowRuleSet, WorkspaceRule, should_float_with_title,
};
use tessera_core::workspace::WorkspaceScope;

fn rules_with(floating_rules: Vec<WindowRule>) -> WindowRuleSet {
    WindowRuleSet {
        floating_rules,
        ..WindowRuleSet::default()
    }
}

fn float_reason(
    rules: &WindowRuleSet,
    identity: &ApplicationIdentity,
    title: Option<&str>,
) -> FloatReason {
    rules.should_float_identity(identity, WindowRole::Normal, title)
}

fn full_identity() -> ApplicationIdentity {
    ApplicationIdentity::new()
        .with_wm_class("Mail")
        .with_bundle_id("org.example.mail")
        .with_process_name("mail-bin")
        .with_app_user_model_id("Example.Mail")
        .with_app_id("example-mail-pkg")
}

fn identified_window(id: u64, instance: &str, class: &str) -> Window {
    let mut w = window_on(id, OutputId::new(0), WorkspaceId::new(0));
    w.observed.frame = Some(Rect::new(0, 0, 800, 600).unwrap());
    w.observed.identity.instance = instance.into();
    w.observed.identity.class = class.into();
    w.observed.client = Rect::new(0, 0, 800, 600);
    w
}

#[test]
fn each_identity_field_selects_only_its_own_field() {
    let identity = full_identity();
    let selectors = [
        RuleSelector::new(IdentityField::WmClass, "Mail"),
        RuleSelector::new(IdentityField::BundleId, "org.example.*"),
        RuleSelector::new(IdentityField::ProcessName, "mail-bin"),
        RuleSelector::new(IdentityField::AppUserModelId, "Example.Mail"),
        RuleSelector::new(IdentityField::AppId, "example-mail-pkg"),
        RuleSelector::new(IdentityField::Any, "example-mail-pkg"),
    ];
    for selector in selectors {
        let rules = rules_with(vec![WindowRule::with_selector(selector.clone())]);
        assert_eq!(
            float_reason(&rules, &identity, None),
            FloatReason::ConfiguredFloating,
            "{selector:?} must match the full identity"
        );
        // The wrong fields carry this selector's pattern, never its own field:
        // only its own field may match.
        let pattern = &selector.pattern;
        let wrong_fields_probe = ApplicationIdentity {
            wm_class: (selector.field != tessera_core::model::IdentityField::WmClass)
                .then(|| pattern.clone()),
            bundle_id: (selector.field != tessera_core::model::IdentityField::BundleId)
                .then(|| pattern.clone()),
            process_name: (selector.field != tessera_core::model::IdentityField::ProcessName)
                .then(|| pattern.clone()),
            app_user_model_id: (selector.field
                != tessera_core::model::IdentityField::AppUserModelId)
                .then(|| pattern.clone()),
            app_id: (selector.field != tessera_core::model::IdentityField::AppId)
                .then(|| pattern.clone()),
            reported_class: None,
        };
        let reason = float_reason(&rules, &wrong_fields_probe, None);
        let expected = if selector.field == tessera_core::model::IdentityField::Any {
            FloatReason::ConfiguredFloating
        } else {
            FloatReason::NotFloating
        };
        assert_eq!(
            reason, expected,
            "{selector:?} matched on wrong fields: {wrong_fields_probe:?}"
        );
    }
}

#[test]
fn first_rule_that_identifies_the_application_decides_and_order_breaks_ties() {
    let identity = full_identity();

    // Both rules identify this application. The first one carries a title
    // filter the title does not satisfy, so it decides: no float, and the
    // later whole-application rule is not consulted.
    let title_first = rules_with(vec![
        WindowRule::with_selector(RuleSelector::new(IdentityField::BundleId, "org.example.*"))
            .with_title_patterns(["^Compose$"]),
        WindowRule::with_selector(RuleSelector::new(IdentityField::ProcessName, "mail-bin")),
    ]);
    assert_eq!(
        float_reason(&title_first, &identity, Some("Inbox")),
        FloatReason::NotFloating
    );
    assert_eq!(
        float_reason(&title_first, &identity, Some("Compose")),
        FloatReason::ConfiguredFloating
    );

    // Swapping the declaration order flips the winner: the whole-application
    // rule now decides and floats every title.
    let app_first = rules_with(vec![
        WindowRule::with_selector(RuleSelector::new(IdentityField::ProcessName, "mail-bin")),
        WindowRule::with_selector(RuleSelector::new(IdentityField::BundleId, "org.example.*"))
            .with_title_patterns(["^Compose$"]),
    ]);
    assert_eq!(
        float_reason(&app_first, &identity, Some("Inbox")),
        FloatReason::ConfiguredFloating
    );
}

#[test]
fn non_identifying_earlier_rules_do_not_shadow_a_later_match() {
    let identity = ApplicationIdentity::new().with_app_id("example-mail-pkg");
    let rules = rules_with(vec![
        WindowRule::with_selector(RuleSelector::new(IdentityField::WmClass, "Other")),
        WindowRule::with_selector(RuleSelector::new(IdentityField::ProcessName, "other-bin")),
        WindowRule::with_selector(RuleSelector::new(IdentityField::BundleId, "org.other.*")),
        WindowRule::with_selector(RuleSelector::new(IdentityField::AppId, "example-mail-pkg")),
    ]);
    assert_eq!(
        float_reason(&rules, &identity, None),
        FloatReason::ConfiguredFloating
    );
}

/// A title filter refines what an application's rule floats, so the rule still
/// decides for the titles it rejects. A role picks the windows the rule is
/// about: a rule for another role is skipped, so the rules after it decide. It
/// still names the application, though, and the legacy list does not float it
/// either: that list carries the id of every configured entry, role-qualified
/// ones included, so consulting it would float every window of the application.
#[test]
fn a_rule_for_another_window_role_does_not_shadow_later_rules() {
    let normal = identified_window(1, "gimp", "gimp");
    let mut dialog = identified_window(2, "gimp", "gimp");
    dialog.observed.parent = ParentRelation::Parent(tessera_core::layout::WindowId::new(99));
    let dialog_rule = || {
        WindowRule::with_selector(RuleSelector::new(IdentityField::WmClass, "gimp"))
            .with_role(WindowRole::Dialog)
    };

    let rules = rules_with(vec![
        dialog_rule(),
        WindowRule::with_selector(RuleSelector::new(IdentityField::WmClass, "gimp"))
            .with_title_patterns(["Export"]),
    ]);
    assert_eq!(
        should_float_with_title(&normal, &rules, Some("Export Image")),
        FloatReason::ConfiguredFloating,
        "the title rule after the dialog rule decides for a normal window"
    );
    assert_eq!(
        should_float_with_title(&dialog, &rules, Some("Palette")),
        FloatReason::ConfiguredFloating,
        "the dialog rule still decides for the dialog it names"
    );

    let with_legacy = WindowRuleSet {
        floating_rules: vec![dialog_rule()],
        ..WindowRuleSet::default()
    };
    assert_eq!(
        should_float_with_title(&normal, &with_legacy, None),
        FloatReason::NotFloating,
        "a dialog rule keeps the other windows of its application tiled"
    );

    let role_only = rules_with(vec![
        WindowRule::new("").with_role(WindowRole::Dialog),
        WindowRule::new("gimp"),
    ]);
    assert_eq!(
        should_float_with_title(&normal, &role_only, None),
        FloatReason::ConfiguredFloating,
        "a rule that names only a role is skipped for another role"
    );
}

/// The same for an application identity and a role (the other evaluator of the
/// same rules). `should_float_identity` answers `Transient` for a dialog before
/// any rule, so the dialog case asks the rule set directly.
#[test]
fn a_rule_for_another_window_role_does_not_shadow_later_rules_for_an_identity() {
    let identity = ApplicationIdentity::new().with_wm_class("gimp");
    let dialog_rule = || {
        WindowRule::with_selector(RuleSelector::new(IdentityField::WmClass, "gimp"))
            .with_role(WindowRole::Dialog)
    };

    let rules = rules_with(vec![
        dialog_rule(),
        WindowRule::with_selector(RuleSelector::new(IdentityField::WmClass, "gimp"))
            .with_title_patterns(["Export"]),
    ]);
    assert_eq!(
        float_reason(&rules, &identity, Some("Export Image")),
        FloatReason::ConfiguredFloating,
        "the title rule after the dialog rule decides for a normal window"
    );
    assert!(
        rules.matches_identity(&identity, WindowRole::Dialog, Some("Palette")),
        "the dialog rule still decides for the dialog it names"
    );

    let with_legacy = WindowRuleSet {
        floating_rules: vec![dialog_rule()],
        ..WindowRuleSet::default()
    };
    assert_eq!(
        float_reason(&with_legacy, &identity, None),
        FloatReason::NotFloating,
        "a dialog rule keeps the other windows of its application tiled"
    );

    let role_only = rules_with(vec![
        WindowRule::new("").with_role(WindowRole::Dialog),
        WindowRule::with_selector(RuleSelector::new(IdentityField::WmClass, "gimp")),
    ]);
    assert_eq!(
        float_reason(&role_only, &identity, None),
        FloatReason::ConfiguredFloating,
        "a rule that names only a role is skipped for another role"
    );
}

#[test]
fn unusable_rules_are_skipped_and_later_rules_still_match() {
    let identity = ApplicationIdentity::new().with_wm_class("Mail");

    // A rule with no id, selector or role identifies nothing.
    let empty = WindowRule::new("");
    assert!(!empty.matches(&identity, WindowRole::Normal, None));

    // A rule that sets both an id and a selector is ambiguous and never matches.
    let ambiguous = WindowRule::with_selector(RuleSelector::new(IdentityField::WmClass, "Mail"));
    let ambiguous = WindowRule {
        id: "Mail".into(),
        ..ambiguous
    };
    assert!(!ambiguous.matches(&identity, WindowRole::Normal, None));

    let rules = WindowRuleSet {
        floating_rules: vec![empty, WindowRule::new("Mail")],
        ..WindowRuleSet::default()
    };
    // The empty rule is skipped; the valid rule floats.
    assert_eq!(
        float_reason(&rules, &identity, None),
        FloatReason::ConfiguredFloating
    );

    // Workspace rules: empty id and a scope for another output are skipped.
    let ws_rules = WindowRuleSet {
        workspace_rules: vec![
            WorkspaceRule::new("", 9),
            WorkspaceRule::scoped("mail", 8, WorkspaceScope::PerOutput(OutputId::new(7))),
            WorkspaceRule::new("mail", 3),
            WorkspaceRule::new("mail", 5),
        ],
        ..WindowRuleSet::default()
    };
    let win = identified_window(1, "mail", "Mail");
    assert_eq!(
        workspace_for(&win, &ws_rules, None),
        Some(WorkspaceId::new(3))
    );
}

#[test]
fn title_scoped_effects_apply_together_and_do_not_leak_to_sibling_windows() {
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles("Mail", ["^Compose$"])],
        workspace_rules: vec![WorkspaceRule {
            enabled: true,
            id: "Mail".into(),
            window_titles: vec!["^Compose$".into()],
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(4),
            ),
            scope: None,
        }],
        ..WindowRuleSet::default()
    };
    let compose = identified_window(1, "mail", "Mail");
    let inbox = identified_window(2, "mail", "Mail");

    // Both effects land on the matching window...
    assert_eq!(
        should_float_with_title(&compose, &rules, Some("Compose")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        workspace_for(&compose, &rules, Some("Compose")),
        Some(WorkspaceId::new(4))
    );

    // ...and neither reaches a sibling window of the same application, nor an
    // untitled one, regardless of evaluation order.
    for (win, title) in [(&inbox, Some("Inbox")), (&inbox, None)] {
        assert_eq!(
            should_float_with_title(win, &rules, title),
            FloatReason::NotFloating
        );
        assert_eq!(workspace_for(win, &rules, title), None);
    }
    assert_eq!(
        should_float_with_title(&compose, &rules, Some("Compose")),
        FloatReason::ConfiguredFloating
    );

    // Sticky only vetoes the workspace effect; the float effect is independent.
    let mut sticky = identified_window(3, "mail", "Mail");
    sticky.observed.membership = tessera_core::observed::WindowMembership::All;
    assert_eq!(
        should_float_with_title(&sticky, &rules, Some("Compose")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(workspace_for(&sticky, &rules, Some("Compose")), None);

    // The X11 instance string identifies the application as well as the class.
    let by_instance = identified_window(4, "Mail", "Other");
    assert_eq!(
        should_float_with_title(&by_instance, &rules, Some("Compose")),
        FloatReason::ConfiguredFloating
    );
}
