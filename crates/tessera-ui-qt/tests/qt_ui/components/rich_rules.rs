// SPDX-License-Identifier: GPL-3.0-or-later
//! The order of the workspace rules: which rows carry the controls that move them, what a move
//! asks the session for and what a refused move leaves. The buttons are the ones the tree
//! declares; pressing them is what the reader does.

use std::cell::RefCell;
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;
use tessera_ui::ChangeFailure;
use tessera_ui::preferences::{
    OpenWindows, PreferencesChange, PreferencesModel, RulesState, WorkspaceAssignmentRow,
};

use crate::support;
use crate::support::fixtures::{Probe, QmlProbe};
use tessera_ui_qt::platform::bridge;

use super::common::{Rules, Session};

/// Three workspace rules `a`, `b`, `c` and one exception; the session records every
/// change, or refuses it all when `refuse`.
fn rules() -> RulesState {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = vec![FloatingBundle {
        bundle_id: "org.x".to_owned(),
        window_titles: Vec::new(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }];
    model.workspace_assignment_rows = ["a", "b", "c"]
        .iter()
        .zip(0..)
        .map(|(app, workspace)| WorkspaceAssignmentRow {
            id: (*app).to_owned(),
            window_titles: Vec::new(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(workspace),
            ),
            enabled: true,
        })
        .collect();
    RulesState::new(model, localizer, Rc::new(|| OpenWindows::Unsupported), None)
}

fn move_area(
    rules: &RulesState,
    index: usize,
    earlier: bool,
    refuse: bool,
    sent: &Rc<RefCell<Vec<PreferencesChange>>>,
) -> Result<(), ChangeFailure> {
    let Some(ask) = rules.ask_move_area_rule(index, earlier) else {
        return Ok(());
    };
    let outcome = if refuse {
        Err(ChangeFailure::Rejected("read-only".to_owned()))
    } else {
        sent.borrow_mut().push(ask.change.clone());
        Ok(())
    };
    rules.settle(ask, &outcome)
}

fn area_order(rules: &RulesState) -> Vec<String> {
    rules.area_rows().into_iter().map(|row| row.app).collect()
}

/// Checks `page`, whose area rules are for `a`, `b` and `a` again: the last one never applies
/// while the first one is there, and its row says so, drawn and to a screen reader.
fn warns_about_the_later_rule(page: &Rules) {
    let warning = page.state.text("ui-rules-shadowed-warning");
    let drawn = |index: usize| {
        let note = format!("rules-areas-shadowed-{index}");
        (page.exists(&note) && page.visible(&note)).then(|| page.text(&note, "text"))
    };
    let heard = |index: usize| {
        page.root
            .accessible_description(&format!("rules-areas-row-{index}"))
            .unwrap_or_default()
    };
    assert_eq!(drawn(2).as_ref(), Some(&warning), "the later rule warns");
    assert_eq!(heard(2), warning, "a screen reader says it with the rule");
    for index in 0..2 {
        assert_eq!(drawn(index), None, "rule {index} applies");
        assert_eq!(heard(index), "", "rule {index} applies");
    }
    page.held.borrow_mut().workspace_assignment_rows.remove(0);
    bridge::announce(bridge::Announcement::Refresh);
    support::settle();
    assert_eq!(area_keys(page).len(), 2);
    assert_eq!(
        drawn(1),
        None,
        "without the earlier rule the later one applies"
    );
    assert_eq!(heard(1), "");
}

crate::support::qt_tests! {
    fn a_rule_that_never_applies_says_so_in_its_row() {
        let page = Session::with(&[])
            .assigned(&[("a", 0), ("b", 1), ("a", 2)])
            .open();
        warns_about_the_later_rule(&page);
    }

    fn a_rule_that_never_applies_says_so_in_the_compact_window() {
        let probe = QmlProbe::write_file(
            "RulesCompact.qml",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/qml/RulesCompact.qml"
            )),
        );
        let page = Session::with(&[])
            .assigned(&[("a", 0), ("b", 1), ("a", 2)])
            .open_at(&probe.url);
        warns_about_the_later_rule(&page);
    }

    fn a_rule_for_a_workspace_this_session_cannot_use_says_so_in_its_row() {
        let page = Session::with(&[]).assigned(&[("a", 0)]).without_areas().open();
        let reason = page.held.borrow().general.workspace_assignments_unsupported.clone();
        let reason = reason.expect("the session gives a reason");
        assert!(page.visible("rules-areas-idle-0"));
        assert_eq!(page.text("rules-areas-idle-0", "text"), reason);
        assert_eq!(
            page.root.accessible_description("rules-areas-row-0"),
            Some(reason),
            "a screen reader says it with the rule"
        );
    }

    fn an_area_rule_row_has_move_controls_and_an_exception_has_none() {
        let page = Session::with(&[])
            .assigned(&[("a", 0), ("b", 1), ("c", 2)])
            .open();
        for index in 0..3 {
            for earlier in ["move-earlier", "move-later"] {
                assert!(
                    page.exists(&format!("rules-areas-{earlier}-{index}")),
                    "the workspace rule {index} carries {earlier}"
                );
            }
        }
        for earlier in ["move-earlier", "move-later"] {
            assert!(
                !page.exists(&format!("rules-exceptions-{earlier}-0")),
                "an exception has no order to change"
            );
        }
        assert_eq!(
            page.text("rules-areas-move-earlier-0", "enabled"),
            "false",
            "the first rule cannot go earlier"
        );
        assert_eq!(
            page.text("rules-areas-move-later-0", "enabled"),
            "true",
            "and it can go later"
        );
    }

    fn alt_arrow_moves_the_focused_area_rule_and_announces_its_position() {
        let rules = rules();
        let sent = Rc::<RefCell<Vec<PreferencesChange>>>::default();
        let row = rules.area_rows()[0].clone();
        let announced = rules
            .moved_message(&row, 1)
            .resolve(&tessera_i18n::Localizer::with_locale("en"));
        assert!(
            announced.contains('2') && announced.contains(&row.app),
            "a move is announced with the place the rule takes: {announced}"
        );
        assert_eq!(
            move_area(&rules, 0, false, false, &sent),
            Ok(()),
            "the rule goes one place later"
        );
        assert_eq!(
            *sent.borrow(),
            [PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 }]
        );
        assert_eq!(area_order(&rules), ["b", "a", "c"]);

        // The page draws that order: the rows follow the session.
        let page = Session::with(&[])
            .assigned(&[("a", 0), ("b", 1), ("c", 2)])
            .open();
        let order = |page: &Rules| -> Vec<String> {
            page.rule_rows()
                .iter()
                .filter(|(list, _)| list == "areas")
                .map(|(list, key)| page.node_text(&format!("/{list}/list/row:{key}/copy/words/when/app")))
                .collect()
        };
        // The rows name the applications by their display names: `a` is listed as "A".
        let named = |texts: &[String], apps: [&str; 3]| {
            texts.len() == 3 && texts.iter().zip(apps).all(|(text, app)| text.ends_with(app))
        };
        assert!(named(&order(&page), ["A", "B", "C"]), "{:?}", order(&page));
        page.click("rules-areas-move-later-0");
        assert_eq!(
            page.sent(),
            [PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 }],
            "the move is asked of the session"
        );
        assert!(
            named(&order(&page), ["B", "A", "C"]),
            "the rows follow the session: {:?}",
            order(&page)
        );
    }

    fn a_refused_move_leaves_the_order_and_says_so() {
        let rules = rules();
        let sent = Rc::<RefCell<Vec<PreferencesChange>>>::default();
        assert_eq!(
            move_area(&rules, 0, false, true, &sent),
            Err(ChangeFailure::Rejected("read-only".to_owned()))
        );
        assert_eq!(area_order(&rules), ["a", "b", "c"], "the order is the session's");

        let page = Session::with(&[])
            .assigned(&[("a", 0), ("b", 1), ("c", 2)])
            .refusing("read-only")
            .open();
        let before = area_keys(&page);
        page.click("rules-areas-move-later-0");
        assert_eq!(
            page.sent(),
            [PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 }],
            "the move is asked, and refused"
        );
        assert_eq!(area_keys(&page), before, "the order is unchanged");
    }
}

/// The keys of the workspace-rule rows, in the order the page lists them.
fn area_keys(page: &Rules) -> Vec<String> {
    page.rule_rows()
        .into_iter()
        .filter(|(list, _)| list == "areas")
        .map(|(_, key)| key)
        .collect()
}
