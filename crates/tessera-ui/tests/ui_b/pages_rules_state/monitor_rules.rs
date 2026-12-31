// SPDX-License-Identifier: GPL-3.0-or-later
//! The rules that open a window on a monitor, where the system sends no window to a workspace.

use super::*;
use rstest::rstest;
use tessera_core::rules::{RuleDestination, StableMonitor};
use tessera_ui::Platform;
use tessera_ui::toolkit::event::reorder::ordered_rows;
use tessera_ui_test_support::test_support::platform_session::apply_platform_session;

fn monitor(key: &str) -> StableMonitor {
    StableMonitor::new(key, format!("Display {key}")).expect("a monitor has a key and a name")
}

fn on_monitor(key: &str) -> RuleDestination {
    RuleDestination::current_on(monitor(key))
}

/// A session of `platform` with the monitors `connected` and a rule for each of `rules`.
fn session(
    platform: Platform,
    connected: &[&str],
    rules: &[(&str, RuleDestination)],
) -> PreferencesModel {
    let mut model = model();
    model.rule_monitor_choices = connected.iter().map(|key| monitor(key)).collect();
    model.workspace_assignment_rows = rules
        .iter()
        .map(|(app, destination)| WorkspaceAssignmentRow {
            id: (*app).to_owned(),
            window_titles: Vec::new(),
            destination: destination.clone(),
            enabled: true,
        })
        .collect();
    apply_platform_session(&mut model, &Localizer::with_locale("en"), platform);
    model
}

#[rstest]
#[case::macos(Platform::MacOs)]
#[case::windows(Platform::Windows)]
fn a_monitor_rule_gets_its_row_when_it_is_saved(#[case] platform: Platform) {
    let (mut state, asked) = Session::default().page_over(session(platform, &["one", "two"], &[]));
    assert!(missing(state.tree(), &page().child("areas")));

    new_rule(&mut state);
    type_app(&mut state, "org.slack.Slack");
    let then = dialog_id().child("then");
    state.on_event(&then.child("float").child("switch"), Edit::Toggle(false));
    state.on_event(&then.child("monitor").child("choice"), Edit::Choice(2));
    press(&mut state, &save_id());

    assert!(
        matches!(
            &asked.borrow()[..],
            [PreferencesChange::AddRule { effect: RuleEffect::Workspace(to), .. }]
                if *to == on_monitor("two")
        ),
        "{asked:?}"
    );
    let row = rows(&state, "areas").remove(0);
    assert!(card(&state, &row).contains("display two"));
    assert_eq!(focus_of(&state), row);
}

#[rstest]
#[case::macos(Platform::MacOs, &["one", "two"])]
#[case::macos_one_monitor_left(Platform::MacOs, &["one"])]
#[case::windows(Platform::Windows, &["one", "two"])]
#[case::windows_one_monitor_left(Platform::Windows, &["one"])]
fn a_monitor_rule_is_edited_turned_off_and_removed(
    #[case] platform: Platform,
    #[case] connected: &[&str],
) {
    let rules = [("org.slack.Slack", on_monitor("two"))];
    let (mut state, asked) = Session::default().page_over(session(platform, connected, &rules));
    let row = rows(&state, "areas").remove(0);

    press(&mut state, &rules::control_id(&row, "edit"));
    let choice = dialog_id().child("then").child("monitor").child("choice");
    let chosen = dialog_node(&state, &choice);
    assert_eq!(chosen.options[chosen.selected.unwrap()].key, "two");
    press(&mut state, &dialog_id().child("footer").child("cancel"));

    let switch = rules::control_id(&row, "enabled");
    state.on_event(&switch, Edit::Toggle(false));
    assert_eq!(node(state.tree(), &switch).state, NodeState::Checked(false));

    press(&mut state, &rules::control_id(&row, "remove"));
    assert!(missing(state.tree(), &page().child("areas")));
    press(
        &mut state,
        &page().keyed("toast", "removed").child("action"),
    );
    assert_eq!(rows(&state, "areas"), [row]);
    assert_eq!(asked.borrow().len(), 3, "{asked:?}");
}

#[rstest]
#[case::linux(Platform::Linux, "Open in workspace")]
#[case::macos(Platform::MacOs, "Open on a monitor")]
#[case::windows(Platform::Windows, "Open on a monitor")]
fn the_list_is_named_after_what_its_rules_can_do(#[case] platform: Platform, #[case] title: &str) {
    let rules = [("org.slack.Slack", on_monitor("two"))];
    let (state, _) = Session::default().page_over(session(platform, &["one", "two"], &rules));

    let heading = node(state.tree(), &page().child("areas").child("heading"));
    let words = Localizer::with_locale("en");
    assert_eq!(heading.text.as_ref().unwrap().resolve(&words), title);
    assert_eq!(ordered_rows(state.tree()).count(), 1);
}

/// A rule out of the configuration of another system: it stays in the list, with the reason.
#[rstest]
#[case::linux(Platform::Linux, false)]
#[case::macos(Platform::MacOs, true)]
#[case::windows(Platform::Windows, true)]
fn a_rule_for_a_workspace_says_why_it_does_nothing(#[case] platform: Platform, #[case] idle: bool) {
    let named = RuleDestination::named(tessera_core::model::WorkspaceId::new(1));
    let rules = [
        ("org.slack.Slack", named),
        ("org.mozilla.firefox", on_monitor("one")),
    ];
    let model = session(platform, &["one"], &rules);
    let reason = model.general.workspace_assignments_unsupported.clone();
    let (state, _) = Session::default().page_over(model);

    let notes: Vec<_> = rows(&state, "areas")
        .iter()
        .map(|row| {
            state
                .tree()
                .get(&row.child("idle"))
                .and_then(|note| note.text.as_ref())
                .map(|text| text.resolve(&Localizer::with_locale("en")))
        })
        .collect();
    assert_eq!(notes, [reason, None]);
    assert_eq!(notes[0].is_some(), idle);
}
