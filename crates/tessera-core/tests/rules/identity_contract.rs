// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{
    ApplicationIdentity, IdentityField, OutputId, RuleSelector, WindowRole, WorkspaceId,
};
use tessera_core::observed::Window;
use tessera_core::observed::{Observed, ParentRelation};
use tessera_core::rules::{FloatReason, WindowRule, WindowRuleSet, should_float};

fn test_snapshot(instance: &str, class: &str) -> Window {
    let mut w = Window::new(WindowId::new(1), OutputId::new(0), WorkspaceId::new(0));
    w.observed.identity.instance = instance.into();
    w.observed.identity.class = class.into();
    w.observed.client = Rect::new(0, 0, 800, 600);
    w
}

#[test]
fn a_rule_matching_a_wm_class_still_matches_after_the_rename() {
    let wm_class_rule = WindowRule::new("org.xfce.*");
    let bundle_rule =
        WindowRule::with_selector(RuleSelector::new(IdentityField::BundleId, "com.apple.*"));

    let x11_identity = ApplicationIdentity::new().with_wm_class("org.xfce.Terminal");
    let macos_identity = ApplicationIdentity::new().with_bundle_id("com.apple.Terminal");

    assert!(wm_class_rule.matches(&x11_identity, WindowRole::Normal, None));
    assert!(!wm_class_rule.matches(&macos_identity, WindowRole::Normal, None));

    assert!(bundle_rule.matches(&macos_identity, WindowRole::Normal, None));
    assert!(!bundle_rule.matches(&x11_identity, WindowRole::Normal, None));
}

#[test]
fn window_role_semantics_and_classification() {
    let normal = WindowRole::Normal;
    assert!(normal.is_tileable());
    assert!(!normal.is_floating());
    assert!(!normal.is_system_surface());
    assert_eq!(normal.as_str(), "normal");

    let dialog = WindowRole::Dialog;
    assert!(!dialog.is_tileable());
    assert!(dialog.is_floating());
    assert!(!dialog.is_system_surface());

    let modal = WindowRole::Modal;
    assert!(!modal.is_tileable());
    assert!(modal.is_floating());
    assert!(!modal.is_system_surface());

    for surface in [WindowRole::Desktop, WindowRole::Dock, WindowRole::Splash] {
        assert!(!surface.is_tileable());
        assert!(!surface.is_floating());
        assert!(surface.is_system_surface());
    }
}

#[test]
fn rule_matching_refinement_by_window_titles() {
    let rule = WindowRule::with_selector(RuleSelector::new(
        IdentityField::BundleId,
        "com.apple.finder",
    ))
    .with_title_patterns(["^Copy$"]);
    let identity = ApplicationIdentity::new().with_bundle_id("com.apple.finder");

    assert!(rule.matches(&identity, WindowRole::Normal, Some("Copy")));
    assert!(!rule.matches(&identity, WindowRole::Normal, Some("Documents")));
    assert!(!rule.matches(&identity, WindowRole::Normal, None));
}

#[test]
fn rule_with_both_id_and_selector_is_inactive() {
    let ambiguous_rule = WindowRule {
        enabled: true,
        id: "firefox".into(),
        window_titles: Vec::new(),
        selector: Some(RuleSelector::new(
            IdentityField::BundleId,
            "org.mozilla.firefox",
        )),
        role: None,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    };
    let identity = ApplicationIdentity::new()
        .with_wm_class("firefox")
        .with_bundle_id("org.mozilla.firefox");

    assert!(!ambiguous_rule.matches(&identity, WindowRole::Normal, None));
}

#[test]
fn rule_matching_filtered_by_window_role() {
    let dialog_rule =
        WindowRule::with_selector(RuleSelector::new(IdentityField::ProcessName, "slack"))
            .with_role(WindowRole::Dialog);
    let identity = ApplicationIdentity::new().with_process_name("slack");

    assert!(dialog_rule.matches(&identity, WindowRole::Dialog, None));
    assert!(!dialog_rule.matches(&identity, WindowRole::Normal, None));
    assert!(!dialog_rule.matches(&identity, WindowRole::Modal, None));
}

#[test]
fn window_snapshot_backward_compatible_adaptation() {
    let snapshot = test_snapshot("terminal", "org.xfce.Terminal");
    let identity = snapshot.application_identity();
    assert_eq!(identity.wm_class, Some("org.xfce.Terminal".into()));
    assert_eq!(identity.bundle_id, None);
    assert_eq!(snapshot.window_role(), WindowRole::Normal);

    let mut modal_snapshot = snapshot.clone();
    modal_snapshot.observed.modal = Observed::Known(true);
    assert_eq!(modal_snapshot.window_role(), WindowRole::Modal);

    let mut transient_snapshot = snapshot;
    transient_snapshot.observed.parent = ParentRelation::Parent(WindowId::new(99));
    assert_eq!(transient_snapshot.window_role(), WindowRole::Dialog);

    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::new("org.xfce.Terminal")],
        floating_is_blacklist: true,
        ..Default::default()
    };
    let normal_win = test_snapshot("terminal", "org.xfce.Terminal");
    assert_eq!(
        should_float(&normal_win, &rules),
        FloatReason::ConfiguredFloating
    );
}

#[test]
fn the_class_lands_in_the_identity_field_the_backend_declared() {
    let at = |field| {
        let mut w = test_snapshot("com.apple.Terminal", "com.apple.Terminal");
        w.observed.identity.class_field = field;
        w
    };
    let bundle = at(IdentityField::BundleId);
    let bundle_identity = bundle.application_identity();
    assert_eq!(
        bundle_identity.bundle_id.as_deref(),
        Some("com.apple.Terminal")
    );
    assert_eq!(bundle_identity.wm_class, None);
    let by_bundle =
        WindowRule::with_selector(RuleSelector::new(IdentityField::BundleId, "com.apple.*"));
    let by_wm_class =
        WindowRule::with_selector(RuleSelector::new(IdentityField::WmClass, "com.apple.*"));
    assert!(by_bundle.matches(&bundle_identity, bundle.window_role(), None));
    assert!(!by_wm_class.matches(&bundle_identity, bundle.window_role(), None));

    let app_id = at(IdentityField::AppId).application_identity();
    assert_eq!(app_id.app_id.as_deref(), Some("com.apple.Terminal"));
    assert_eq!(app_id.wm_class, None);
    assert!(
        WindowRule::with_selector(RuleSelector::new(IdentityField::AppId, "com.apple.*")).matches(
            &app_id,
            WindowRole::Normal,
            None
        )
    );

    let wm_class = at(IdentityField::WmClass).application_identity();
    assert_eq!(wm_class.wm_class.as_deref(), Some("com.apple.Terminal"));
    assert_eq!(at(IdentityField::Any).application_identity(), wm_class);

    let mut unknown = test_snapshot("", "");
    unknown.observed.identity.class_field = IdentityField::BundleId;
    assert!(unknown.application_identity().is_empty());
}
