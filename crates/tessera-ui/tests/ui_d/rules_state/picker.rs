// SPDX-License-Identifier: GPL-3.0-or-later
//! The windows the rule editors offer: the preview says which windows a rule reaches and
//! every row names the application the way the user knows it.

use tessera_ui::preferences::{OpenWindowRow, RuleCondition, app_display_name};

use crate::rules_state::rules::{model_of, named_window, rules_over, window};

#[test]
fn the_preview_asks_for_an_app_and_then_says_what_the_rule_reaches() {
    let (rules, localizer) = rules_over(model_of(&[]), vec![window("firefox", Some("Mozilla"))]);

    let without_app = rules.rule_preview("", &RuleCondition::App);
    assert_eq!(
        without_app.count_text,
        localizer.text("ui-rule-editor-preview-pick-app")
    );
    assert_eq!(without_app.hint, None);

    let (rules, localizer) = rules_over(model_of(&[]), Vec::new());
    let without_window = rules.rule_preview("firefox", &RuleCondition::App);
    assert_eq!(without_window.count_text, rules.preview_count_text(0));
    assert_eq!(
        without_window.hint,
        Some(localizer.text("ui-rule-editor-preview-future")),
        "no open window matches: the rule waits for the next ones"
    );

    let (rules, _) = rules_over(model_of(&[]), vec![window("firefox", Some("Mozilla"))]);
    let reached = rules.rule_preview("firefox", &RuleCondition::App);
    assert_eq!(reached.count_text, rules.preview_count_text(1));
    assert_eq!(reached.hint, None);
}

#[test]
fn the_rule_shows_the_name_the_user_knows_the_application_by() {
    let (rules, _) = rules_over(
        model_of(&[("com.apple.calculator", &[])]),
        vec![named_window("com.apple.calculator", Some("Calculator"))],
    );

    let row = rules.rows().remove(0);
    assert_eq!(
        rules.row_parts(&row).app,
        "Calculator",
        "the rule names the application as the user knows it"
    );
    assert_eq!(
        rules.row_parts(&row).app_id,
        "com.apple.calculator",
        "the row keeps the id of the application, the one the rule saves"
    );
    assert_eq!(
        rules.rule_label(&row),
        "Calculator · all windows",
        "the label of the rule names the application as the user knows it"
    );
}

#[test]
fn a_plain_id_with_no_open_window_reads_with_a_capital() {
    assert_eq!(app_display_name(&[], "firefox"), "Firefox");
    assert_eq!(app_display_name(&[], "xterm"), "Xterm");
}

#[test]
fn the_system_name_still_wins_over_the_id() {
    let open: [OpenWindowRow; 1] = [named_window("firefox", Some("Firefox Web Browser"))];
    assert_eq!(app_display_name(&open, "firefox"), "Firefox Web Browser");
}

#[test]
fn an_id_that_carries_its_own_shape_stays_as_it_is() {
    assert_eq!(
        app_display_name(&[], "org.mozilla.firefox"),
        "org.mozilla.firefox"
    );
    assert_eq!(app_display_name(&[], "iTerm2"), "iTerm2");
    assert_eq!(app_display_name(&[], "^fire.*"), "^fire.*");
}
