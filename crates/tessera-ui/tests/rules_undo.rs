// SPDX-License-Identifier: GPL-3.0-or-later
//! The undo of a removal the session refused and saved later: the host's retry of the
//! "not saved" line writes the very change the page sent, and the page then reads the session
//! again. The neutral state decides that the removal is applied at that read, so the Undo is
//! on offer and puts the rule back in its place, whichever library retried.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::rules::{self as page_rules, RulesPageState};
use tessera_ui::preferences::{
    ChangeFailure, OpenWindows, PreferencesChange, PreferencesModel, RulesState,
};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::test_support::session::Rig;

mod common;

use common::rules::{assignment, bundle};

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn page() -> NodeId {
    page_rules::page_id(&window().child("content"))
}

fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.floating.applications = vec![
        bundle("one", &[], true),
        bundle("two", &[], true),
        bundle("three", &[], true),
    ];
    model.workspace_assignment_rows = vec![
        assignment("slack", &[], 0, true),
        assignment("mail", &[], 1, true),
        assignment("chat", &[], 2, true),
    ];
    model
}

/// A session that writes only while `writable`, and keeps the change it refused.
struct Session {
    model: Rc<RefCell<PreferencesModel>>,
    writable: Rc<Cell<bool>>,
    refused: Rc<RefCell<Option<PreferencesChange>>>,
}

impl Session {
    /// What the host's retry does: writes the change it kept, as the session would.
    fn retry(&self) {
        let change = self.refused.borrow_mut().take().expect("a refused change");
        apply(&mut self.model.borrow_mut(), change);
    }
}

fn apply(model: &mut PreferencesModel, change: PreferencesChange) {
    match change {
        PreferencesChange::RemoveFloatingRule { index } => {
            model.floating.applications.remove(index);
        }
        PreferencesChange::RemoveWorkspaceAssignment { index } => {
            model.workspace_assignment_rows.remove(index);
        }
        PreferencesChange::RestoreFloatingRule { removed } => {
            model
                .floating
                .applications
                .insert(removed.index, removed.bundle);
        }
        PreferencesChange::RestoreWorkspaceAssignment { index, row } => {
            model.workspace_assignment_rows.insert(index, row);
        }
        other => panic!("not a removal or an undo: {other:?}"),
    }
}

fn session_page() -> (Rig<RulesPageState>, Session) {
    let start = model();
    let session = Session {
        model: Rc::new(RefCell::new(start.clone())),
        writable: Rc::new(Cell::new(false)),
        refused: Rc::default(),
    };
    let (held, writable, refused) = (
        Rc::clone(&session.model),
        Rc::clone(&session.writable),
        Rc::clone(&session.refused),
    );
    let write = Rc::clone(&session.model);
    let state = RulesState::new(
        start,
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let page = RulesPageState::new(window(), state, Box::new(move || held.borrow().clone()));
    let page = Rig::new(page, move |change| {
        if writable.get() {
            apply(&mut write.borrow_mut(), change);
            Ok(())
        } else {
            *refused.borrow_mut() = Some(change);
            Err(ChangeFailure::NotSaved {
                message: "not saved".to_owned(),
                detail: "read-only".to_owned(),
            })
        }
    });
    (page, session)
}

fn row(state: &RulesPageState, list: &'static str, at: usize) -> NodeId {
    state
        .tree()
        .get(&page().child(list).child("list"))
        .expect("the list")
        .children
        .iter()
        .filter(|row| row.kind == NodeKind::ListRow)
        .nth(at)
        .expect("the row")
        .id
        .clone()
}

fn assert_undo_puts_the_rule_back(list: &'static str, at: usize) {
    let (mut state, session) = session_page();
    let before = session.model.borrow().clone();
    let toast = page().keyed("toast", "removed");

    state.on_event(
        &page_rules::control_id(&row(&state, list, at), "remove"),
        Edit::Press,
    );
    assert!(
        !state.refusals().is_empty(),
        "{list}: the session refused the removal"
    );
    assert!(
        state.tree().get(&toast).is_none(),
        "{list}: nothing removed yet"
    );

    session.writable.set(true);
    session.retry();
    state.session_changed();
    assert_ne!(
        *session.model.borrow(),
        before,
        "{list}: the retry removed it"
    );
    assert!(
        state.tree().get(&toast).is_some(),
        "{list}: the removal the retry saved can be taken back"
    );

    let refusals = state.refusals().len();
    state.on_event(&toast.child("action"), Edit::Press);
    assert_eq!(state.refusals().len(), refusals, "the undo is written");
    state.session_changed();
    assert_eq!(
        *session.model.borrow(),
        before,
        "{list}: the rule is back in its place"
    );
    assert!(
        state.tree().get(&toast).is_none(),
        "{list}: the undo is spent"
    );
}

#[test]
fn a_floating_rule_removed_by_a_retry_can_be_undone_in_its_place() {
    assert_undo_puts_the_rule_back("exceptions", 1);
}

#[test]
fn a_workspace_rule_removed_by_a_retry_can_be_undone_in_its_place() {
    assert_undo_puts_the_rule_back("areas", 1);
}

#[test]
fn a_removal_the_session_never_writes_offers_no_undo() {
    let (mut state, session) = session_page();

    state.on_event(
        &page_rules::control_id(&row(&state, "exceptions", 1), "remove"),
        Edit::Press,
    );
    assert!(!state.refusals().is_empty());
    state.session_changed();

    assert!(
        state
            .tree()
            .get(&page().keyed("toast", "removed"))
            .is_none(),
        "a refused removal that is not written leaves no undo"
    );
    assert_eq!(*session.model.borrow(), model());
}
