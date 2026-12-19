// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::model::{ApplicationIdentity, IdentityField, RuleSelector, WindowRole};
use tessera_core::rules::{FloatReason, WindowRule, WindowRuleSet};

#[test]
fn wayland_app_id_rule_matching() {
    let wayland_app = ApplicationIdentity::new().with_app_id("org.gnome.Nautilus");
    let other_wayland_app = ApplicationIdentity::new().with_app_id("org.gnome.Calculator");

    let rule = WindowRule::with_selector(RuleSelector::new(
        IdentityField::AppId,
        "org.gnome.Nautilus",
    ));
    assert!(rule.matches(&wayland_app, WindowRole::Normal, None));
    assert!(!rule.matches(&other_wayland_app, WindowRole::Normal, None));

    // Wildcard matching on app_id
    let wildcard_rule =
        WindowRule::with_selector(RuleSelector::new(IdentityField::AppId, "org.gnome.*"));
    assert!(wildcard_rule.matches(&wayland_app, WindowRole::Normal, None));
    assert!(wildcard_rule.matches(&other_wayland_app, WindowRole::Normal, None));

    // Ensure selector constructor directly matches
    let selector = RuleSelector::new(IdentityField::AppId, "org.gnome.Nautilus");
    assert!(selector.matches(&wayland_app));
    assert!(!selector.matches(&other_wayland_app));
}

#[test]
fn macos_bundle_id_rule_matching() {
    let macos_app = ApplicationIdentity::new().with_bundle_id("com.apple.finder");
    let safari_app = ApplicationIdentity::new().with_bundle_id("com.apple.Safari");

    let rule = WindowRule::with_selector(RuleSelector::new(
        IdentityField::BundleId,
        "com.apple.finder",
    ));
    assert!(rule.matches(&macos_app, WindowRole::Normal, None));
    assert!(!rule.matches(&safari_app, WindowRole::Normal, None));

    let prefix_rule =
        WindowRule::with_selector(RuleSelector::new(IdentityField::BundleId, "com.apple.*"));
    assert!(prefix_rule.matches(&macos_app, WindowRole::Normal, None));
    assert!(prefix_rule.matches(&safari_app, WindowRole::Normal, None));

    let selector = RuleSelector::new(IdentityField::BundleId, "com.apple.finder");
    assert!(selector.matches(&macos_app));
    assert!(!selector.matches(&safari_app));
}

#[test]
fn windows_process_name_and_aumid_rule_matching() {
    let win_app = ApplicationIdentity::new()
        .with_process_name("explorer.exe")
        .with_app_user_model_id("Microsoft.Windows.Explorer");
    let cmd_app = ApplicationIdentity::new().with_process_name("cmd.exe");

    let proc_rule = WindowRule::with_selector(RuleSelector::new(
        IdentityField::ProcessName,
        "explorer.exe",
    ));
    assert!(proc_rule.matches(&win_app, WindowRole::Normal, None));
    assert!(!proc_rule.matches(&cmd_app, WindowRole::Normal, None));

    let aumid_rule = WindowRule::with_selector(RuleSelector::new(
        IdentityField::AppUserModelId,
        "Microsoft.Windows.*",
    ));
    assert!(aumid_rule.matches(&win_app, WindowRole::Normal, None));
    assert!(!aumid_rule.matches(&cmd_app, WindowRole::Normal, None));

    let proc_selector = RuleSelector::new(IdentityField::ProcessName, "explorer.exe");
    assert!(proc_selector.matches(&win_app));
    assert!(!proc_selector.matches(&cmd_app));

    let aumid_selector =
        RuleSelector::new(IdentityField::AppUserModelId, "Microsoft.Windows.Explorer");
    assert!(aumid_selector.matches(&win_app));
    assert!(!aumid_selector.matches(&cmd_app));
}

#[test]
fn x11_wm_class_rule_matching() {
    let x11_app = ApplicationIdentity::from_wm_class("Alacritty");
    let xterm_app = ApplicationIdentity::from_wm_class("xterm");

    let rule = WindowRule::with_selector(RuleSelector::new(IdentityField::WmClass, "Alacritty"));
    assert!(rule.matches(&x11_app, WindowRole::Normal, None));
    assert!(!rule.matches(&xterm_app, WindowRole::Normal, None));

    let selector = RuleSelector::new(IdentityField::WmClass, "Alacritty");
    assert!(selector.matches(&x11_app));
    assert!(!selector.matches(&xterm_app));
}

#[test]
fn cross_platform_agnostic_any_field_matching() {
    let x11_client = ApplicationIdentity::from_wm_class("slack");
    let macos_client = ApplicationIdentity::new().with_bundle_id("com.tinyspeck.slackmacgap");
    let wayland_client = ApplicationIdentity::new().with_app_id("com.slack.Slack");
    let windows_client = ApplicationIdentity::new().with_process_name("slack.exe");
    let non_slack = ApplicationIdentity::new().with_app_id("org.mozilla.firefox");

    let agnostic_rule = WindowRule::with_selector(RuleSelector::new(IdentityField::Any, "*slack*"));
    assert!(agnostic_rule.matches(&x11_client, WindowRole::Normal, None));
    assert!(agnostic_rule.matches(&macos_client, WindowRole::Normal, None));
    assert!(agnostic_rule.matches(&wayland_client, WindowRole::Normal, None));
    assert!(agnostic_rule.matches(&windows_client, WindowRole::Normal, None));
    assert!(!agnostic_rule.matches(&non_slack, WindowRole::Normal, None));
}

#[test]
fn role_and_title_filtering_across_platforms() {
    let mac_dialog = ApplicationIdentity::new().with_bundle_id("com.apple.Preferences");
    let wayland_window = ApplicationIdentity::new().with_app_id("org.gnome.Settings");

    let dialog_rule = WindowRule::with_selector(RuleSelector::new(
        IdentityField::BundleId,
        "com.apple.Preferences",
    ))
    .with_role(WindowRole::Dialog);
    assert!(dialog_rule.matches(&mac_dialog, WindowRole::Dialog, None));
    assert!(!dialog_rule.matches(&mac_dialog, WindowRole::Normal, None));

    let title_rule = WindowRule::with_selector(RuleSelector::new(
        IdentityField::AppId,
        "org.gnome.Settings",
    ))
    .with_title_patterns(["^Network.*", "^Bluetooth.*"]);
    assert!(title_rule.matches(
        &wayland_window,
        WindowRole::Normal,
        Some("Network Settings")
    ));
    assert!(title_rule.matches(
        &wayland_window,
        WindowRole::Normal,
        Some("Bluetooth Devices")
    ));
    assert!(!title_rule.matches(&wayland_window, WindowRole::Normal, Some("Sound Settings")));
    assert!(!title_rule.matches(&wayland_window, WindowRole::Normal, None));
}

#[test]
fn should_float_cross_platform_identity_evaluation() {
    let rules = WindowRuleSet {
        floating_rules: vec![
            WindowRule::with_selector(RuleSelector::new(
                IdentityField::BundleId,
                "com.apple.Calculator",
            )),
            WindowRule::with_selector(RuleSelector::new(
                IdentityField::AppId,
                "org.gnome.Calculator",
            )),
            WindowRule::with_selector(RuleSelector::new(IdentityField::ProcessName, "calc.exe")),
        ],
        ..WindowRuleSet::default()
    };

    // Blacklist mode (default)
    let mac_calc = ApplicationIdentity::new().with_bundle_id("com.apple.Calculator");
    let wayland_calc = ApplicationIdentity::new().with_app_id("org.gnome.Calculator");
    let win_calc = ApplicationIdentity::new().with_process_name("calc.exe");
    let other_app = ApplicationIdentity::new().with_app_id("org.gnome.Nautilus");

    assert_eq!(
        rules.should_float_identity(&mac_calc, WindowRole::Normal, None),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        rules.should_float_identity(&wayland_calc, WindowRole::Normal, None),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        rules.should_float_identity(&win_calc, WindowRole::Normal, None),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        rules.should_float_identity(&other_app, WindowRole::Normal, None),
        FloatReason::NotFloating
    );

    // Whitelist mode
    let mut whitelist_rules = rules.clone();
    whitelist_rules.floating_is_blacklist = false;

    // In whitelist mode, matching rules can tile (NotConfiguredFloating)
    assert_eq!(
        whitelist_rules.should_float_identity(&mac_calc, WindowRole::Normal, None),
        FloatReason::NotConfiguredFloating
    );
    // While unlisted applications float (ConfiguredFloating)
    assert_eq!(
        whitelist_rules.should_float_identity(&other_app, WindowRole::Normal, None),
        FloatReason::ConfiguredFloating
    );
}

#[test]
fn an_executable_rule_matches_a_window_whose_class_differs() {
    use tessera_core::WindowIdentity;

    let window = WindowIdentity {
        class: "org.example.Shell".into(),
        executable: "firefox".into(),
        class_field: IdentityField::AppId,
        ..WindowIdentity::default()
    };
    let rule = WindowRule::with_selector(RuleSelector::new(IdentityField::ProcessName, "firefox"));
    assert!(rule.matches(&window.application_identity(), WindowRole::Normal, None));

    let other = WindowIdentity {
        executable: "chromium".into(),
        ..window.clone()
    };
    assert!(!rule.matches(&other.application_identity(), WindowRole::Normal, None));

    let no_executable = WindowIdentity {
        executable: "".into(),
        ..window
    };
    assert!(!rule.matches(
        &no_executable.application_identity(),
        WindowRole::Normal,
        None
    ));
}

#[test]
fn an_executable_alone_names_the_application() {
    use tessera_core::WindowIdentity;

    let window = WindowIdentity {
        executable: "notepad.exe".into(),
        ..WindowIdentity::default()
    };
    let rule =
        WindowRule::with_selector(RuleSelector::new(IdentityField::ProcessName, "notepad.exe"));
    assert!(rule.matches(&window.application_identity(), WindowRole::Normal, None));
}
#[test]
fn legacy_rule_matches_reported_class_on_identity_path_for_other_class_fields() {
    use tessera_core::WindowIdentity;

    let identity = WindowIdentity {
        class: "org.example.App".into(),
        class_field: IdentityField::AppId,
        ..WindowIdentity::default()
    }
    .application_identity();
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::new("ORG.EXAMPLE.APP")],
        floating_is_blacklist: true,
        ..WindowRuleSet::default()
    };

    assert_eq!(
        rules.should_float_identity(&identity, WindowRole::Normal, None),
        FloatReason::ConfiguredFloating
    );
}
