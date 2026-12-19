// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract tests for the `float-small-windows` rule and its interaction with
//! the other float reasons.
//!
//! The rule floats any window whose frame is strictly below the threshold on
//! both axes, regardless of its type. Tessera mirrors that rule in
//! `rules::should_float_with_title`; these tests pin the observable behavior so
//! the tiling grid cannot silently change under it.

use crate::rules::windows::window_on;
use tessera_core::observed::ParentRelation;

use tessera_core::geometry::Rect;
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::observed::Window;
use tessera_core::rules::{
    FloatReason, WindowRule, WindowRuleSet, should_float, should_float_with_title,
};

fn sized_window(instance: &str, size: (u32, u32)) -> Window {
    let mut w = window_on(1, OutputId::new(0), WorkspaceId::new(0));
    w.observed.identity.instance = instance.into();
    w.observed.identity.class = instance.into();
    w.observed.client = Rect::new(0, 0, size.0, size.1);
    w
}

fn small_rules(enabled: bool) -> WindowRuleSet {
    WindowRuleSet {
        float_small_windows: enabled,
        // Drop the default Tessera self-float entries so only the window under
        // test is evaluated.
        floating_rules: Vec::new(),
        floating_is_blacklist: true,
        ..WindowRuleSet::default()
    }
}

#[test]
fn small_dialog_floats_when_float_small_windows_is_enabled() {
    // A dialog without transient/modal flags is only caught by the size rule.
    let dialog = sized_window("gtk-dialog", (320, 180));

    assert_eq!(
        should_float(&dialog, &small_rules(true)),
        FloatReason::SmallWindow
    );
}

#[test]
fn small_dialog_tiles_when_float_small_windows_is_disabled() {
    let dialog = sized_window("gtk-dialog", (320, 180));

    assert_eq!(
        should_float(&dialog, &small_rules(false)),
        FloatReason::NotFloating
    );
}

#[test]
fn small_normal_app_window_floats_by_size() {
    // There is no type exemption for ordinary applications, so a small
    // terminal or editor client floats under the default rule set.
    let terminal = sized_window("xterm", (300, 200));

    assert_eq!(
        should_float(&terminal, &WindowRuleSet::default()),
        FloatReason::SmallWindow
    );
}

#[test]
fn normal_app_window_at_or_above_threshold_tiles() {
    let rules = WindowRuleSet::default();

    assert_eq!(
        should_float(&sized_window("firefox", (800, 600)), &rules),
        FloatReason::NotFloating
    );
    // Exactly the threshold on one axis is not "strictly below" on both.
    assert_eq!(
        should_float(&sized_window("firefox", (500, 600)), &rules),
        FloatReason::NotFloating
    );
    assert_eq!(
        should_float(&sized_window("firefox", (400, 500)), &rules),
        FloatReason::NotFloating
    );
}

#[test]
fn size_rule_requires_both_axes_below_threshold() {
    let rules = small_rules(true);

    assert_eq!(
        should_float(&sized_window("editor", (499, 900)), &rules),
        FloatReason::NotFloating
    );
    assert_eq!(
        should_float(&sized_window("editor", (900, 499)), &rules),
        FloatReason::NotFloating
    );
    assert_eq!(
        should_float(&sized_window("editor", (499, 499)), &rules),
        FloatReason::SmallWindow
    );
}

#[test]
fn whitelist_match_still_subject_to_size_rule() {
    // Whitelist mode: a listed window is explicitly allowed to tile, but the
    // size rule runs after the list check and still floats a small window.
    let rules = WindowRuleSet {
        floating_is_blacklist: false,
        floating_rules: vec![WindowRule::new("xterm")],
        ..small_rules(true)
    };

    assert_eq!(
        should_float(&sized_window("xterm", (300, 200)), &rules),
        FloatReason::SmallWindow
    );
    assert_eq!(
        should_float(&sized_window("xterm", (900, 700)), &rules),
        FloatReason::NotConfiguredFloating
    );
}

#[test]
fn configured_blacklist_rule_beats_small_size() {
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::new("pavucontrol")],
        ..small_rules(true)
    };

    assert_eq!(
        should_float(&sized_window("pavucontrol", (300, 200)), &rules),
        FloatReason::ConfiguredFloating
    );
}

#[test]
fn title_rule_does_not_change_size_decision_for_other_titles() {
    let rules = WindowRuleSet {
        floating_rules: vec![WindowRule::with_titles("xterm", ["^Preferences$"])],
        ..small_rules(true)
    };
    let small = sized_window("xterm", (300, 200));

    // The title rule matches only "Preferences"; other titles fall through to
    // the size rule, which floats the small window anyway.
    assert_eq!(
        should_float_with_title(&small, &rules, Some("Preferences")),
        FloatReason::ConfiguredFloating
    );
    assert_eq!(
        should_float_with_title(&small, &rules, Some("Shell")),
        FloatReason::SmallWindow
    );
}

#[test]
fn should_float_is_deterministic_across_repeated_evaluations() {
    let rules = WindowRuleSet::default();
    let mut transient_dialog = sized_window("gtk-dialog", (320, 180));
    transient_dialog.observed.parent =
        ParentRelation::Parent(tessera_core::layout::WindowId::new(99));
    let cases = [
        sized_window("xterm", (300, 200)),
        sized_window("firefox", (1200, 900)),
        transient_dialog,
    ];

    for case in &cases {
        let first = should_float(case, &rules);
        for _ in 0..16 {
            assert_eq!(should_float(case, &rules), first);
        }
    }
}
