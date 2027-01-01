// SPDX-License-Identifier: GPL-3.0-or-later
//! The rules that open a window on a monitor, where the system sends no window to a workspace.

use super::keys::{heard, press_order};
use super::*;
use rstest::rstest;
use tessera_core::model::WorkspaceId;
use tessera_core::rules::{DestinationWorkspace, RuleDestination, StableMonitor};
use tessera_ui::Platform;
use tessera_ui::preferences::OrderArrow;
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
    let named = RuleDestination::named(WorkspaceId::new(1));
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

#[rstest]
#[case::linux(Platform::Linux, "is now workspace rule 2.")]
#[case::macos(Platform::MacOs, "is now monitor rule 2.")]
#[case::windows(Platform::Windows, "is now monitor rule 2.")]
fn a_moved_rule_is_announced_as_a_rule_of_its_list(#[case] platform: Platform, #[case] end: &str) {
    let rules = [
        ("org.slack.Slack", on_monitor("one")),
        ("org.mozilla.firefox", on_monitor("two")),
    ];
    let (mut state, _) = Session::default().page_over(session(platform, &["one", "two"], &rules));
    let first = rows(&state, "areas").remove(0);

    assert!(press_order(&mut state, &first, OrderArrow::Down));

    let said = heard(&state).expect("the new place is heard");
    assert!(said.ends_with(end), "{said}");
}

/// What the tester says about where Firefox opens: the outcome in the trail of the rule, then the
/// line with its reason.
#[rstest]
#[case::linux_monitor(Platform::Linux, false, [
    "Opens on Display two", "Opens on Display two", "— workspace rule #1: “Firefox · all windows”",
])]
#[case::linux_both(Platform::Linux, true, [
    "Opens in Workspace 2 on Display two",
    "Opens in Workspace 2 on Display two",
    "— workspace rule #1: “Firefox · all windows”",
])]
#[case::macos_monitor(Platform::MacOs, false, [
    "Opens on Display two", "Opens on Display two", "— 1st monitor rule: “Firefox · all windows”",
])]
#[case::windows_both(Platform::Windows, true, [
    "Opens on Display two", "Opens on Display two", "— 1st monitor rule: “Firefox · all windows”",
])]
fn the_tester_names_the_monitor(
    #[case] platform: Platform,
    #[case] names_a_workspace: bool,
    #[case] said: [&str; 3],
) {
    let [outcome, what, why] = said;
    let mut destination = on_monitor("two");
    if names_a_workspace {
        destination.workspace = DestinationWorkspace::Named(WorkspaceId::new(1));
    }
    let rules = [("org.mozilla.firefox", destination)];
    let (state, _) = Session::default().page_over(session(platform, &["one", "two"], &rules));

    let lines = page().child("test").child("verdict").child("lines");
    let words = Localizer::with_locale("en");
    let text = |id: NodeId| {
        node(state.tree(), &id)
            .text
            .as_ref()
            .map(|text| text.resolve(&words))
    };
    let trail = text(lines.child("chain").child("trail")).expect("a rule decides");
    assert!(trail.ends_with(&format!("→ {outcome}")), "{trail}");
    let place = lines.keyed("line", "1");
    assert_eq!(text(place.child("what")).as_deref(), Some(what));
    assert_eq!(text(place.child("why")).as_deref(), Some(why));
}

/// The editor hides the workspace where the system sends no window to one. An edit keeps it, also
/// when the monitor goes.
#[rstest]
#[case::another_application(false, "org.slack.Beta")]
#[case::no_monitor(true, "org.slack.Slack")]
fn a_saved_edit_keeps_the_hidden_workspace(
    #[values(Platform::MacOs, Platform::Windows)] platform: Platform,
    #[case] any_monitor: bool,
    #[case] renamed: &str,
) {
    let workspace = RuleDestination::named(WorkspaceId::new(1));
    let mut destination = on_monitor("two");
    destination.workspace = workspace.workspace;
    let rules = [("org.slack.Slack", destination.clone())];
    let (mut state, asked) =
        Session::default().page_over(session(platform, &["one", "two"], &rules));
    let row = rows(&state, "areas").remove(0);

    press(&mut state, &rules::control_id(&row, "edit"));
    let then = dialog_id().child("then");
    let area = then.child("area");
    assert!(missing(state.dialog().unwrap(), &area.child("choice")));
    type_app(&mut state, renamed);
    if any_monitor {
        state.on_event(&then.child("monitor").child("choice"), Edit::Choice(0));
        destination = workspace;
    }
    press(&mut state, &save_id());

    let asked = asked.borrow();
    let [PreferencesChange::ReplaceRule { app, effect, .. }] = &asked[..] else {
        panic!("one rule is rewritten: {asked:?}");
    };
    assert_eq!(app, renamed);
    assert_eq!(*effect, RuleEffect::Workspace(destination));
    assert!(state.dialog().is_none(), "the editor closes");
}
