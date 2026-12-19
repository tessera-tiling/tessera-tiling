// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::observed::Window;
use tessera_core::observed::{Observed, ParentRelation};
use tessera_core::rules::{
    FloatReason, WindowRule, WindowRuleSet, should_float, should_float_with_title,
};

fn sample_window(instance: &str, class: &str) -> Window {
    let mut w = Window::new(WindowId::new(42), OutputId::new(1), WorkspaceId::new(0));
    w.observed.identity.instance = instance.into();
    w.observed.identity.class = class.into();
    w.observed.client = Rect::new(0, 0, 800, 600);
    w
}

#[test]
fn exact_title_match_blacklist() {
    let window = sample_window("Navigator", "firefox");
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles(
            "firefox",
            vec!["Preferences", "Page Info"],
        )],
        ..WindowRuleSet::default()
    };

    // Matching titles float with ConfiguredFloating.
    assert_eq!(
        should_float_with_title(&window, &rules, Some("Preferences")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules, Some("Page Info")),
        FloatReason::ConfiguredFloating
    );

    // Matching is case-sensitive: "preferences" and "PREFERENCES" do not match.
    assert_eq!(
        should_float_with_title(&window, &rules, Some("preferences")),
        FloatReason::NotFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules, Some("PREFERENCES")),
        FloatReason::NotFloating
    );

    // Non-matching title tiles (NotFloating).
    assert_eq!(
        should_float_with_title(&window, &rules, Some("Mozilla Firefox")),
        FloatReason::NotFloating
    );

    // Matching is unanchored: substring match floats.
    assert_eq!(
        should_float_with_title(&window, &rules, Some("Preferences Dialog")),
        FloatReason::ConfiguredFloating
    );

    // Anchored rule enforces full string match.
    let anchored_rules = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles("firefox", vec!["^Preferences$"])],
        ..WindowRuleSet::default()
    };
    assert_eq!(
        should_float_with_title(&window, &anchored_rules, Some("Preferences")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &anchored_rules, Some("Preferences Dialog")),
        FloatReason::NotFloating
    );
}

#[test]
fn exact_title_match_whitelist() {
    let window = sample_window("Navigator", "firefox");
    let other_window = sample_window("gimp", "Gimp");
    let rules = WindowRuleSet {
        floating_is_blacklist: false,
        floating_rules: vec![WindowRule::with_titles("firefox", vec!["Main Browser"])],
        ..WindowRuleSet::default()
    };

    // Whitelisted title tiles (NotConfiguredFloating).
    assert_eq!(
        should_float_with_title(&window, &rules, Some("Main Browser")),
        FloatReason::NotConfiguredFloating
    );
    // Case-sensitive whitelist: "main browser" does not match rule, so it floats.
    assert_eq!(
        should_float_with_title(&window, &rules, Some("main browser")),
        FloatReason::ConfiguredFloating
    );

    // Unmatched title in whitelist floats.
    assert_eq!(
        should_float_with_title(&window, &rules, Some("Preferences")),
        FloatReason::ConfiguredFloating
    );

    // Different application in whitelist floats.
    assert_eq!(
        should_float_with_title(&other_window, &rules, Some("Main Browser")),
        FloatReason::ConfiguredFloating
    );
}

#[test]
fn regex_title_match() {
    let window = sample_window("code", "Code");

    // Prefix-anchored regex: "^Settings"
    let rules_prefix = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles("Code", vec!["^Settings"])],
        ..WindowRuleSet::default()
    };
    assert_eq!(
        should_float_with_title(&window, &rules_prefix, Some("Settings - General")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules_prefix, Some("Settings")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules_prefix, Some("User Settings")),
        FloatReason::NotFloating
    );

    // Suffix-anchored regex: "Dialog$"
    let rules_suffix = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles("Code", vec!["Dialog$"])],
        ..WindowRuleSet::default()
    };
    assert_eq!(
        should_float_with_title(&window, &rules_suffix, Some("Open File Dialog")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules_suffix, Some("Dialog")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules_suffix, Some("Dialog Window")),
        FloatReason::NotFloating
    );

    // Infix regex: "Doc.*Draft"
    let rules_infix = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles("Code", vec!["Doc.*Draft"])],
        ..WindowRuleSet::default()
    };
    assert_eq!(
        should_float_with_title(&window, &rules_infix, Some("Document 1 Final Draft")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules_infix, Some("DocDraft")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules_infix, Some("Document")),
        FloatReason::NotFloating
    );

    // Case-sensitive by default, but supports (?i) flag for case-insensitivity
    let rules_case_sensitive = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles("Code", vec!["find.*replace"])],
        ..WindowRuleSet::default()
    };
    assert_eq!(
        should_float_with_title(&window, &rules_case_sensitive, Some("find and replace")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules_case_sensitive, Some("Find and Replace")),
        FloatReason::NotFloating
    );

    let rules_case_insensitive = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles("Code", vec!["(?i)find.*replace"])],
        ..WindowRuleSet::default()
    };
    assert_eq!(
        should_float_with_title(
            &window,
            &rules_case_insensitive,
            Some("Find and Replace in Workspace")
        ),
        FloatReason::ConfiguredFloating
    );
}

#[test]
fn invalid_regex_title_pattern_does_not_panic_and_does_not_match() {
    let window = sample_window("Navigator", "firefox");
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles(
            "firefox",
            vec!["(unclosed group", "[a-z"],
        )],
        ..WindowRuleSet::default()
    };

    assert_eq!(
        should_float_with_title(&window, &rules, Some("anything")),
        FloatReason::NotFloating
    );
}

#[test]
fn empty_title_list_matching_whole_app() {
    let window = sample_window("Navigator", "firefox");
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::new("firefox")],
        ..WindowRuleSet::default()
    };

    // Any title matches.
    assert_eq!(
        should_float_with_title(&window, &rules, Some("Preferences")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules, Some("Mozilla Firefox")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules, Some("")),
        FloatReason::ConfiguredFloating
    );

    // Window without title also matches whole-app rule.
    assert_eq!(
        should_float_with_title(&window, &rules, None),
        FloatReason::ConfiguredFloating
    );

    // Backward-compatible should_float matches whole-app rule.
    assert_eq!(
        should_float(&window, &rules),
        FloatReason::ConfiguredFloating
    );

    // In whitelist mode, empty title list allows the entire app to tile.
    let whitelist_rules = WindowRuleSet {
        floating_is_blacklist: false,
        floating_rules: vec![WindowRule::new("firefox")],
        ..WindowRuleSet::default()
    };

    assert_eq!(
        should_float_with_title(&window, &whitelist_rules, Some("Any Title")),
        FloatReason::NotConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &whitelist_rules, None),
        FloatReason::NotConfiguredFloating
    );
    assert_eq!(
        should_float(&window, &whitelist_rules),
        FloatReason::NotConfiguredFloating
    );
}

#[test]
fn window_without_title() {
    let window = sample_window("Navigator", "firefox");
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles(
            "firefox",
            vec!["Preferences", "Dialog.*"],
        )],
        ..WindowRuleSet::default()
    };

    // When a rule has specific title patterns, a window with title None does NOT match.
    assert_eq!(
        should_float_with_title(&window, &rules, None),
        FloatReason::NotFloating
    );

    // Backward-compatible should_float produces identical result to None title.
    assert_eq!(should_float(&window, &rules), FloatReason::NotFloating);

    // In whitelist mode, a window without title does not match the whitelist rule,
    // so it floats as ConfiguredFloating.
    let whitelist_rules = WindowRuleSet {
        floating_is_blacklist: false,
        floating_rules: vec![WindowRule::with_titles("firefox", vec!["Web Browser.*"])],
        ..WindowRuleSet::default()
    };

    assert_eq!(
        should_float_with_title(&window, &whitelist_rules, None),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float(&window, &whitelist_rules),
        FloatReason::ConfiguredFloating
    );
}

#[test]
fn precedence_over_default_tileability() {
    let normal_window = sample_window("xterm", "XTerm");

    // By default without rules, a normal window tiles.
    assert_eq!(
        should_float(&normal_window, &WindowRuleSet::default()),
        FloatReason::NotFloating
    );

    // Adding a matching title rule causes the window to float (overriding default tileability).
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles("XTerm", vec!["Floating Terminal"])],
        ..WindowRuleSet::default()
    };

    assert_eq!(
        should_float_with_title(&normal_window, &rules, Some("Floating Terminal")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&normal_window, &rules, Some("Tiled Terminal")),
        FloatReason::NotFloating
    );

    // A matching title rule wins over every other float reason; a title that does not match
    // leaves the verdict the title-less rules would give.
    let mut modal_window = sample_window("xterm", "XTerm");
    modal_window.observed.modal = Observed::Known(true);
    let mut transient_window = sample_window("xterm", "XTerm");
    transient_window.observed.parent = ParentRelation::Parent(WindowId::new(99));
    let mut fixed_window = sample_window("xterm", "XTerm");
    fixed_window.observed.fixed_size = Observed::Known(true);
    let mut small_window = sample_window("xterm", "XTerm");
    small_window.observed.client = Rect::new(0, 0, 200, 200);
    let competing_windows = [
        transient_window,
        modal_window.clone(),
        fixed_window,
        small_window,
    ];
    for window in &competing_windows {
        assert_eq!(
            should_float_with_title(window, &rules, Some("Floating Terminal")),
            FloatReason::ConfiguredFloating
        );
        assert_eq!(
            should_float_with_title(window, &rules, Some("Other Title")),
            should_float(window, &rules)
        );
    }

    // In whitelist mode:
    // Whitelisted matching window that is modal still floats due to Modal state.
    let whitelist_rules = WindowRuleSet {
        floating_is_blacklist: false,
        floating_rules: vec![WindowRule::with_titles("XTerm", vec!["Terminal"])],
        ..WindowRuleSet::default()
    };

    assert_eq!(
        should_float_with_title(&normal_window, &whitelist_rules, Some("Terminal 1")),
        FloatReason::NotConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&modal_window, &whitelist_rules, Some("Terminal 1")),
        FloatReason::Modal
    );
    // Unlisted modal window floats as ConfiguredFloating (step 1 wins before modal step 3).
    assert_eq!(
        should_float_with_title(&modal_window, &whitelist_rules, Some("Unlisted Title")),
        FloatReason::ConfiguredFloating
    );
}

#[test]
fn a_plain_id_rule_floats_whatever_the_title() {
    let window = sample_window("gimp-2.10", "Gimp-2.10");
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::new("Gimp*")],
        ..WindowRuleSet::default()
    };

    // A rule without title patterns floats whether or not a title is provided.
    assert_eq!(
        should_float(&window, &rules),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules, Some("Toolbox")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules, None),
        FloatReason::ConfiguredFloating
    );
}

#[test]
fn title_specific_rule_does_not_fall_back_to_whole_application_floating() {
    let window = sample_window("terminal", "terminal");
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles("terminal", vec!["Preferences"])],
        floating_is_blacklist: true,
        ..WindowRuleSet::default()
    };

    assert_eq!(
        should_float_with_title(&window, &rules, Some("Main window")),
        FloatReason::NotFloating
    );
    assert_eq!(
        should_float_with_title(&window, &rules, Some("Preferences")),
        FloatReason::ConfiguredFloating
    );
}
