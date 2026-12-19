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

use crate::support::fixtures::Probe;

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
            workspace,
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

crate::support::qt_tests! {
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
        let announced = rules.moved_text(&row, 2);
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
