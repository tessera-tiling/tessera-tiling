// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI rule switch (task 1.7): the neutral Rules page draws one switch per rule,
//! WinUI realizes each as a `ToggleSwitch`, and toggling sends a row-local
//! `SetRuleEnabled` — off saves `enabled: false` on that row only, on clears it.
//! A refused change restores the switch and surfaces the reason instead of saving.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::rules::RulesPageState;
use tessera_ui::preferences::{
    ChangeFailure, OpenWindows, PreferencesChange, PreferencesModel, RuleSource, RulesState,
};
use tessera_ui::toolkit::component::{NodeKind, NodeState};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::test_support::session::Rig;
use tessera_ui_windows::WinUiProfile;

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn model_with_two_rules(localizer: &Localizer, second_enabled: bool) -> PreferencesModel {
    let mut model = PreferencesModel::new(localizer);
    model.floating.applications = vec![
        FloatingBundle {
            bundle_id: "org.mozilla.firefox".to_owned(),
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
        FloatingBundle {
            bundle_id: "org.gnome.Calculator".to_owned(),
            window_titles: Vec::new(),
            enabled: second_enabled,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    ];
    model.workspace_assignment_rows = Vec::new();
    model
}

fn page_over(
    model: PreferencesModel,
    sent: Rc<RefCell<Vec<PreferencesChange>>>,
    on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
) -> Rig<RulesPageState> {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let windows: Vec<tessera_ui::preferences::OpenWindowRow> = Vec::new();
    let state = RulesState::new(
        model.clone(),
        localizer,
        Rc::new(move || OpenWindows::Listed(windows.clone())),
        None,
    );
    let snapshot = move || model.clone();
    let page = RulesPageState::new(window(), state, Box::new(snapshot));
    Rig::new(page, move |change: PreferencesChange| {
        let outcome = on_change(change.clone());
        if outcome.is_ok() {
            sent.borrow_mut().push(change);
        }
        outcome
    })
}

fn switches(page: &RulesPageState) -> Vec<(NodeId, bool)> {
    page.tree()
        .nodes()
        .filter(|node| {
            node.kind == NodeKind::Switch && node.id.to_string().ends_with("controls/enabled")
        })
        .map(|node| {
            (
                node.id.clone(),
                matches!(node.state, NodeState::Checked(true)),
            )
        })
        .collect()
}

/// WinUI realizes every rule switch as a `ToggleSwitch`.
#[test]
fn the_winui_rule_switch_is_a_toggle_switch() {
    assert_eq!(
        WinUiProfile::control(NodeKind::Switch),
        "Microsoft.UI.Xaml.Controls.ToggleSwitch"
    );
    let localizer = Localizer::with_locale("en");
    let sent = Rc::new(RefCell::new(Vec::new()));
    let page = page_over(
        model_with_two_rules(&localizer, true),
        Rc::clone(&sent),
        Rc::new(|_| Ok(())),
    );
    let found = switches(&page);
    assert_eq!(found.len(), 2, "one switch per rule: {found:?}");
    assert!(
        found.iter().all(|(_, on)| *on),
        "both rules start on: {found:?}"
    );
}

/// Off saves `enabled: false` on that row only; on clears it back.
#[test]
fn toggling_a_rule_switch_sends_one_row_local_change() {
    let localizer = Localizer::with_locale("en");
    let sent = Rc::new(RefCell::new(Vec::new()));
    let mut page = page_over(
        model_with_two_rules(&localizer, true),
        Rc::clone(&sent),
        Rc::new(|_| Ok(())),
    );
    let found = switches(&page);
    assert_eq!(found.len(), 2);

    page.on_event(&found[0].0, Edit::Toggle(false));
    assert!(page.refusals().is_empty(), "the session accepts");
    assert_eq!(
        sent.borrow().as_slice(),
        &[PreferencesChange::SetRuleEnabled {
            source: RuleSource::Floating { index: 0 },
            enabled: false,
        }],
        "off touches only the first row"
    );
    let after = switches(&page);
    assert_eq!(after.len(), 2);
    assert!(!after[0].1, "the toggled row is off");
    assert!(after[1].1, "the other row stays on");

    page.on_event(&found[0].0, Edit::Toggle(true));
    assert!(page.refusals().is_empty(), "the session accepts");
    assert_eq!(
        sent.borrow().last(),
        Some(&PreferencesChange::SetRuleEnabled {
            source: RuleSource::Floating { index: 0 },
            enabled: true,
        }),
        "on clears the disabled state"
    );
    assert!(
        switches(&page).iter().all(|(_, on)| *on),
        "both rows are on again"
    );
}

/// A refused change restores the switch and reports the reason instead of saving.
#[test]
fn a_refused_switch_restores_and_reports_the_reason() {
    let localizer = Localizer::with_locale("en");
    let sent = Rc::new(RefCell::new(Vec::new()));
    let mut page = page_over(
        model_with_two_rules(&localizer, true),
        Rc::clone(&sent),
        Rc::new(|_| Err(ChangeFailure::Rejected("read only".to_owned()))),
    );
    let found = switches(&page);
    assert_eq!(found.len(), 2);

    page.on_event(&found[0].0, Edit::Toggle(false));
    let refusals = page.refusals();
    assert!(
        matches!(refusals.as_slice(), [ChangeFailure::Rejected(reason)] if reason == "read only"),
        "the refusal surfaces: {refusals:?}"
    );
    assert!(
        sent.borrow().is_empty(),
        "a refused change is not recorded as saved"
    );
    let after = switches(&page);
    assert_eq!(after.len(), 2);
    assert!(
        after.iter().all(|(_, on)| *on),
        "the switch goes back to the confirmed value: {after:?}"
    );
}
