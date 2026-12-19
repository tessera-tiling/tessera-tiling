// SPDX-License-Identifier: GPL-3.0-or-later
use super::tests::{change, en, prefs};
use super::*;

fn with_outputs(scope: ScopeChoice) -> PreferencesModel {
    let mut model = prefs();
    model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
    model.scope = scope;
    model
}

#[test]
fn the_scope_picks_all_outputs_or_one_output_as_the_preferences_window_does() {
    let model = with_outputs(ScopeChoice::AllOutputs);
    assert_eq!(
        choices("session.scope", &model, &en()),
        [
            en().text("ui-action-scope-all-outputs"),
            en().text("ui-action-scope-output")
        ]
    );
    let pick = |index, model: &PreferencesModel| {
        change_for("session.scope", Edit::Choice(index), model, &en())
    };
    assert_eq!(
        pick(0, &model),
        Some(Ok(PreferencesChange::SelectScope(ScopeChoice::AllOutputs)))
    );
    assert_eq!(
        pick(1, &model),
        Some(Ok(PreferencesChange::SelectScope(ScopeChoice::Output(
            "DP-1".to_owned()
        ))))
    );
    // Choosing "one output" again keeps the output already chosen.
    assert_eq!(
        pick(1, &with_outputs(ScopeChoice::Output("HDMI-1".to_owned()))),
        Some(Ok(PreferencesChange::SelectScope(ScopeChoice::Output(
            "HDMI-1".to_owned()
        ))))
    );
    assert_eq!(pick(2, &model), None);
    // "One output" without a discovered output is not a selectable state.
    assert_eq!(
        pick(1, &prefs()),
        Some(Err(FieldError::new(tessera_i18n::ids::UI_NO_OUTPUT)))
    );
}

#[test]
fn the_output_picks_one_of_the_outputs_the_session_reports() {
    let model = with_outputs(ScopeChoice::Output("DP-1".to_owned()));
    assert_eq!(
        choices("session.output", &model, &en()),
        [
            scope_output_label(&en(), "DP-1"),
            scope_output_label(&en(), "HDMI-1")
        ]
    );
    assert_eq!(
        change_for("session.output", Edit::Choice(1), &model, &en()),
        Some(Ok(PreferencesChange::SelectScope(ScopeChoice::Output(
            "HDMI-1".to_owned()
        ))))
    );
    assert_eq!(
        change_for("session.output", Edit::Choice(2), &model, &en()),
        None
    );
    // Nothing connected: one placeholder option, and nothing to select.
    assert_eq!(
        choices("session.output", &prefs(), &en()),
        [en().text("ui-no-output")]
    );
    assert_eq!(change("session.output", Edit::Choice(0)), None);
}

#[test]
fn the_arrangement_switch_shares_or_splits_the_layouts_per_output() {
    assert_eq!(
        change("session.arrangement", Edit::Toggle(true)),
        Some(Ok(PreferencesChange::SetArrangement(
            ArrangementChoice::IndependentPerOutput
        )))
    );
    assert_eq!(
        change("session.arrangement", Edit::Toggle(false)),
        Some(Ok(PreferencesChange::SetArrangement(
            ArrangementChoice::Shared
        )))
    );
}

#[test]
fn the_window_limits_report_the_whole_numbers_the_preferences_fields_do() {
    assert_eq!(
        change("layouts.min-width", Edit::Number(320)),
        Some(Ok(PreferencesChange::SetWindowMinimumWidth(320)))
    );
    assert_eq!(
        change("layouts.min-height", Edit::Number(240)),
        Some(Ok(PreferencesChange::SetWindowMinimumHeight(240)))
    );
    assert_eq!(
        change("layouts.max-count", Edit::Number(7)),
        Some(Ok(PreferencesChange::SetWindowMaxCount(7)))
    );
    // A margin of 24 pt must move the knob by a visible share of its travel: over a
    // 0..1000 travel the thumb of a 100 pt slider moved 2 pt.
    let (low, high) = slider_bounds("tiling.gap").unwrap();
    assert!(24 * 10 >= high - low, "the knob travel is {low}..{high}");
    for id in [
        "tiling.gap",
        "layouts.min-width",
        "layouts.min-height",
        "layouts.max-count",
        "session.main-pane-ratio",
    ] {
        let (low, high) = slider_bounds(id).unwrap();
        let (min, max) = number_bounds(id).unwrap();
        assert!(
            min <= low && high <= max,
            "{id}: the knob stays inside the limits"
        );
    }
}

#[test]
fn the_overflow_policy_choice_indexes_the_four_policies() {
    let options = choices("layouts.overflow-policy", &prefs(), &en());
    assert_eq!(options.len(), OVERFLOW_POLICY_OPTIONS.len());
    for (index, policy) in OVERFLOW_POLICY_OPTIONS.iter().enumerate() {
        assert_eq!(
            options[index],
            crate::preferences::overflow_policy_option_id(*policy).text(&en())
        );
        assert_eq!(
            change("layouts.overflow-policy", Edit::Choice(index)),
            Some(Ok(PreferencesChange::SetOverflowPolicy(*policy)))
        );
    }
    assert_eq!(change("layouts.overflow-policy", Edit::Choice(99)), None);
}

#[test]
fn the_mcp_mode_choice_is_read_only_or_control() {
    assert_eq!(
        choices("application.mcp-mode", &prefs(), &en()),
        [
            en().text("ui-preferences-mcp-mode-read-only"),
            en().text("ui-preferences-mcp-mode-control")
        ]
    );
    assert_eq!(
        change("application.mcp-mode", Edit::Choice(0)),
        Some(Ok(PreferencesChange::SetMcpMode(McpMode::ReadOnly)))
    );
    assert_eq!(
        change("application.mcp-mode", Edit::Choice(1)),
        Some(Ok(PreferencesChange::SetMcpMode(McpMode::Control)))
    );
}

/// The overlay comes first; index 0 selects it.
#[test]
fn the_overlay_is_the_first_notice_channel() {
    assert_eq!(
        choices("application.notification-style", &prefs(), &en()),
        [
            notification_style_message_id_on(NotificationStyle::Hud, Default::default(), None)
                .text(&en()),
            notification_style_message_id_on(NotificationStyle::System, Default::default(), None)
                .text(&en())
        ]
    );
    assert_eq!(
        change("application.notification-style", Edit::Choice(0)),
        Some(Ok(PreferencesChange::SetNotificationStyle(
            NotificationStyle::Hud
        )))
    );
    assert_eq!(
        change("application.notification-style", Edit::Choice(1)),
        Some(Ok(PreferencesChange::SetNotificationStyle(
            NotificationStyle::System
        )))
    );
}

/// Every control id round-trips name <-> variant, and an unknown id keeps
/// the existing "no edit" result.
#[test]
fn every_control_id_round_trips_and_unknown_ids_change_nothing() {
    for control in ControlId::ALL {
        assert_eq!(ControlId::parse(control.id()), Some(*control));
    }
    let ids: std::collections::HashSet<_> = ControlId::ALL.iter().map(|c| c.id()).collect();
    assert_eq!(ids.len(), ControlId::ALL.len(), "ids are unique");
    assert_eq!(ControlId::parse("tiling.nonexistent"), None);
    let model = prefs();
    let localizer = Localizer::with_locale("en");
    assert!(change_for("tiling.nonexistent", Edit::Toggle(true), &model, &localizer).is_none());
    assert!(choices("tiling.nonexistent", &model, &localizer).is_empty());
    assert_eq!(slider_bounds("tiling.nonexistent"), None);
    assert_eq!(ControlId::parse("tiling.nonexistent"), None);
}
