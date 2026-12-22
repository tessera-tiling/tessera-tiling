// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the rows of a page: the input of a row lands there, a refused input puts its
//! reason under the row, and the tree follows the session's confirmed model.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::ChangeFailure;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::preferences::pages::state::{Escape, RowsState};
use tessera_ui::toolkit::component::{Level, NodeKind, NodeState, NumberState, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::view_model::PreferencesDraft;
use tessera_ui_test_support::test_support::session::Rig;
use tessera_ui_test_support::test_support::{Call, RecordingFactory};

const WIDTH: &str = "layouts.min-width";
const RESIZE: &str = "layouts.resize-interval";

struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 3;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

/// A session that applies the minimum width, or answers `refuse` while it is set.
#[derive(Clone, Default)]
struct Session {
    draft: Rc<RefCell<Option<PreferencesDraft>>>,
    refuse: Rc<RefCell<Option<ChangeFailure>>>,
    sent: Rc<RefCell<Vec<PreferencesChange>>>,
}

impl Session {
    fn state(&self, section: SectionId) -> Rig<RowsState<Plain>> {
        *self.draft.borrow_mut() = Some(PreferencesDraft::for_locale("en"));
        let session = self.clone();
        let on_change = Box::new(move |change: PreferencesChange| {
            session.sent.borrow_mut().push(change.clone());
            if let Some(failure) = session.refuse.borrow().clone() {
                return Err(failure);
            }
            let mut draft = session.draft.borrow_mut();
            let draft = draft.as_mut().expect("the session has a model");
            match change {
                PreferencesChange::SetWindowMinimumWidth(width) => {
                    draft.model.preferences.general.window_minimum_width = width;
                }
                PreferencesChange::SetWindowResizeStep(step) => {
                    draft.model.preferences.layouts.window_resize_step = step;
                }
                _ => {}
            }
            Ok(())
        });
        let session = self.clone();
        let snapshot = Box::new(move || {
            session
                .draft
                .borrow()
                .clone()
                .expect("the session has a model")
        });
        let state = RowsState::new(
            content(),
            section,
            Rc::new(Localizer::with_locale("en")),
            snapshot,
        )
        .expect("the page builds");
        Rig::over(state, on_change)
    }
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn find<'a>(state: &'a RowsState<Plain>, row: &str, kind: NodeKind) -> Option<&'a TreeNode> {
    state
        .tree()
        .nodes()
        .find(|node| node.kind == kind && node.id.key("row") == Some(row))
}

fn width(state: &RowsState<Plain>) -> (NodeId, u32) {
    let (id, number) = width_state(state);
    (id, number.value)
}

fn width_state(state: &RowsState<Plain>) -> (NodeId, NumberState) {
    let node = find(state, WIDTH, NodeKind::Number).expect("the page has the minimum width");
    let NodeState::Number(number) = &node.state else {
        panic!("the minimum width has a number state");
    };
    (node.id.clone(), number.clone())
}

/// What the box of the minimum width shows in place of its value, as the tree tells the peer.
fn width_draft(state: &RowsState<Plain>) -> Option<String> {
    width_state(state).1.draft
}

fn error(state: &RowsState<Plain>) -> Option<&TreeNode> {
    error_of(state, WIDTH)
}

fn error_of<'a>(state: &'a RowsState<Plain>, row: &str) -> Option<&'a TreeNode> {
    find(state, row, NodeKind::Feedback)
}

fn realize(realizer: &mut Realizer<RecordingFactory>, state: &RowsState<Plain>) -> Vec<Call> {
    let before = realizer.factory().calls().len();
    realizer
        .realize(
            state.tree(),
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("the rows realize");
    realizer.factory().calls().split_off(before)
}

#[test]
fn a_refused_edit_puts_its_reason_under_the_row() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let (id, value) = width(&state);

    state
        .on_control(&id, Edit::Text("abc".to_owned()))
        .expect("the rows build");

    let error = error(&state).expect("the refusal is under the row");
    assert_eq!(error.id.key("row"), Some(WIDTH));
    assert_eq!(error.id.to_string().rsplit('/').next(), Some("error"));
    assert_eq!(error.level, Level::Failure);
    assert_eq!(
        error.text.as_ref().map(|text| text.id.as_str()),
        Some("error-ui-preference-number")
    );
    assert_eq!(width(&state).1, value, "the row keeps its confirmed value");
    assert!(session.sent.borrow().is_empty(), "the session is not asked");
}

#[test]
fn a_session_refusal_goes_to_the_feedback_band_and_reverts_the_control() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let (id, value) = width(&state);
    let failure = ChangeFailure::Rejected("no".to_owned());
    *session.refuse.borrow_mut() = Some(failure.clone());

    let effects = state
        .on_control(&id, Edit::Number(value + 1))
        .expect("the rows build");
    assert_eq!(state.refusals(), [failure]);
    assert!(
        effects.contains(&PageEffect::RefreshControl(id.clone())),
        "the control shows the confirmed value again"
    );
    assert!(error(&state).is_none(), "nothing goes under the row");
    assert_eq!(width(&state).1, value);
}

#[test]
fn a_refusal_goes_away_when_the_next_edit_is_accepted() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let (id, value) = width(&state);
    let mut realizer = Realizer::new(RecordingFactory::default());
    realize(&mut realizer, &state);
    state
        .on_control(&id, Edit::Text("abc".to_owned()))
        .expect("a typed refusal is shown under the row");
    realize(&mut realizer, &state);
    let error_id = error(&state).expect("the refusal").id.clone();

    state
        .on_control(&id, Edit::Number(value + 1))
        .expect("the session takes the value");

    assert!(error(&state).is_none());
    assert_eq!(width(&state).1, value + 1);
    let removed: Vec<NodeId> = realize(&mut realizer, &state)
        .into_iter()
        .filter_map(|call| match call {
            Call::Remove { id, .. } => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(removed, [error_id]);
}

#[test]
fn a_value_that_could_not_be_written_stays_in_the_control() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let (id, value) = width(&state);
    let failure = ChangeFailure::NotSaved {
        message: "not saved".to_owned(),
        detail: "disk full".to_owned(),
    };
    *session.refuse.borrow_mut() = Some(failure.clone());

    let effects = state
        .on_control(&id, Edit::Number(value + 1))
        .expect("the rows build");
    assert_eq!(state.refusals(), [failure]);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, PageEffect::RefreshControl(_))),
        "a value not written stays for a retry"
    );
    assert!(error(&state).is_none());
    assert_eq!(
        *session.sent.borrow(),
        [PreferencesChange::SetWindowMinimumWidth(value + 1)]
    );
}

#[test]
fn a_typed_number_that_is_not_a_number_is_refused_with_the_reason_of_the_control() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let (id, _) = width(&state);

    state
        .on_control(&id, Edit::Text("12a".to_owned()))
        .expect("a typed refusal is shown under the row");

    assert_eq!(
        error(&state).and_then(|node| node.text.as_ref().map(|text| text.id.clone())),
        Some("error-ui-preference-number".to_owned())
    );
}

#[test]
fn a_number_out_of_range_is_refused() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let (id, _) = width(&state);
    let NodeState::Number(range) = &find(&state, WIDTH, NodeKind::Number).unwrap().state else {
        panic!("the minimum width has a range");
    };

    state
        .on_control(&id, Edit::Number(range.high + 1))
        .expect("a refusal is shown under the row");

    assert!(error(&state).is_some());
    assert!(session.sent.borrow().is_empty());
}

#[test]
fn the_session_change_rebuilds_the_tree_from_the_model() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let (id, value) = width(&state);
    let before = state.tree().clone();

    session
        .draft
        .borrow_mut()
        .as_mut()
        .unwrap()
        .model
        .preferences
        .general
        .window_minimum_width = value + 7;
    state.session_changed().expect("the page builds");

    assert_eq!(width(&state).1, value + 7);
    let changed: Vec<NodeId> = state
        .tree()
        .nodes()
        .filter(|node| before.get(&node.id) != Some(*node))
        .map(|node| node.id.clone())
        .collect();
    assert!(
        changed
            .iter()
            .all(|changed| *changed == id || id.to_string().starts_with(&changed.to_string())),
        "only the minimum width and its ancestors changed: {changed:?}"
    );
}

#[test]
fn a_disabled_row_answers_nothing() {
    let session = Session::default();
    let mut state = session.state(SectionId::Spacing);
    // The margin size waits for the margins: off, its row is disabled.
    session
        .draft
        .borrow_mut()
        .as_mut()
        .unwrap()
        .model
        .preferences
        .general
        .window_margins = false;
    state.session_changed().expect("the page builds");
    let disabled = find(&state, "tiling.gap", NodeKind::Number).expect("the margin size");
    assert!(!disabled.enabled);
    let disabled = disabled.id.clone();
    let before = state.tree().clone();

    state
        .on_control(&disabled, Edit::Number(1))
        .expect("the rows build");

    assert_eq!(*state.tree(), before);
    assert!(session.sent.borrow().is_empty());
}

fn entry_text(state: &RowsState<Plain>) -> String {
    let node = find(state, RESIZE, NodeKind::Number).expect("the page has the resize interval");
    match &node.state {
        NodeState::Number(number) => number.shown_text(),
        _ => panic!("the resize interval has a number state"),
    }
}

fn resize_id(state: &RowsState<Plain>) -> NodeId {
    find(state, RESIZE, NodeKind::Number)
        .expect("the page has the resize interval")
        .id
        .clone()
}

/// A fractional resize step read from the configuration shows as it is saved: the box keeps
/// the text, the value rests at the nearest whole percent, and nothing is sent.
#[test]
fn a_fractional_resize_step_shows_as_saved() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    session
        .draft
        .borrow_mut()
        .as_mut()
        .unwrap()
        .model
        .preferences
        .layouts
        .window_resize_step = 2.5;
    state.session_changed().expect("the page builds");

    let node = find(&state, RESIZE, NodeKind::Number).expect("the resize interval");
    let NodeState::Number(number) = &node.state else {
        panic!("the resize interval has a number state")
    };
    assert_eq!((number.value, number.draft.as_deref()), (3, Some("2.5")));
    assert!(session.sent.borrow().is_empty());
}

#[test]
fn a_refused_text_stays_in_the_field_as_the_draft() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let id = resize_id(&state);

    state
        .on_control(&id, Edit::Text(String::new()))
        .expect("the rows build");

    assert_eq!(
        entry_text(&state),
        "",
        "the field shows what the reader typed"
    );
    let error = error_of(&state, RESIZE).expect("the refusal is under the row");
    assert_eq!(
        error.text.as_ref().map(|text| text.id.as_str()),
        Some("error-ui-window-resize-interval"),
        "the refusal names the control's reason"
    );
    assert!(
        session.sent.borrow().is_empty(),
        "a refused text is not sent"
    );
}

#[test]
fn the_corrected_value_is_saved_once_and_the_field_shows_it() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let id = resize_id(&state);
    state
        .on_control(&id, Edit::Text(String::new()))
        .expect("the refusal is shown under the row");

    state
        .on_control(&id, Edit::Text("40".to_owned()))
        .expect("the session takes the corrected value");

    assert_eq!(
        *session.sent.borrow(),
        [PreferencesChange::SetWindowResizeStep(40.0)],
        "only the accepted value reaches the session"
    );
    assert_eq!(entry_text(&state), "40");
    assert!(error_of(&state, RESIZE).is_none());
}

#[test]
fn a_save_the_session_did_not_take_keeps_the_typed_text() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let id = resize_id(&state);
    let failure = ChangeFailure::NotSaved {
        message: "not saved".to_owned(),
        detail: "disk full".to_owned(),
    };
    *session.refuse.borrow_mut() = Some(failure.clone());

    let effects = state
        .on_control(&id, Edit::Text("40".to_owned()))
        .expect("the rows build");
    assert_eq!(state.refusals(), [failure]);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, PageEffect::RefreshControl(_))),
        "a value not written stays for a retry"
    );
    assert_eq!(
        entry_text(&state),
        "40",
        "the reader keeps the valid text to retry"
    );
}

/// The refusal notes of the window decorations sit in the card of their group, after the
/// choice, and the page builds as a tree: a note is nested where its id says it is.
#[test]
fn the_decorations_refusal_notes_are_nested_in_their_group_and_the_page_builds() {
    use tessera_ui::preferences::DecorationsSupport;
    use tessera_ui::view_model::UiModel;

    let snapshot = Box::new(|| {
        let mut model = UiModel::for_locale("en");
        model.preferences.general.decorations_support = DecorationsSupport::Supported {
            refusals: vec![
                "One window keeps its frame.".to_owned(),
                "Two more.".to_owned(),
            ],
        };
        PreferencesDraft::from_model(model)
    });
    let state = RowsState::<Plain>::new(
        content(),
        SectionId::Spacing,
        Rc::new(Localizer::with_locale("en")),
        snapshot,
    )
    .expect("the page builds");

    let tree = state.tree();
    let notes: Vec<&TreeNode> = tree
        .nodes()
        .filter(|node| {
            node.kind == NodeKind::Note
                && node
                    .id
                    .key("note")
                    .is_some_and(|id| id.starts_with("spacing.window-decorations-refused"))
        })
        .collect();
    assert_eq!(notes.len(), 2);
    let choice = tree
        .nodes()
        .find(|node| node.id.key("row") == Some("spacing.look"))
        .expect("the choice is a row");
    let card = tree
        .nodes()
        .find(|node| node.kind == NodeKind::Card && choice.id.is_child_of(&node.id))
        .expect("the choice sits in a card");
    for note in &notes {
        assert!(
            note.id.is_child_of(&card.id),
            "{:?} sits in the card",
            note.id
        );
    }
}

#[test]
fn escape_drops_the_refused_text_and_its_reason_and_asks_the_field_to_show_the_value_again() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let id = resize_id(&state);
    let confirmed = entry_text(&state);
    state
        .on_control(&id, Edit::Text(String::new()))
        .expect("the refusal is shown under the row");

    assert_eq!(state.on_escape(), Ok(Escape::Refresh(id.clone())));

    assert_eq!(
        entry_text(&state),
        confirmed,
        "the field shows the value again"
    );
    assert!(
        error_of(&state, RESIZE).is_none(),
        "the reason goes with the draft"
    );
    assert!(
        session.sent.borrow().is_empty(),
        "nothing reaches the session"
    );
}

#[test]
fn escape_drops_the_text_typed_into_a_number_row() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let (id, _) = width(&state);
    state
        .on_control(&id, Edit::Text("12a".to_owned()))
        .expect("a typed refusal is shown under the row");
    assert_eq!(
        width_draft(&state).as_deref(),
        Some("12a"),
        "the tree carries what was typed"
    );

    assert_eq!(state.on_escape(), Ok(Escape::Refresh(id.clone())));

    assert_eq!(width_draft(&state), None, "the box shows the value again");
    assert!(error(&state).is_none());
}

#[test]
fn escape_on_a_row_with_no_draft_changes_nothing() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let (_, _) = width(&state);
    let before = state.tree().clone();

    assert_eq!(state.on_escape(), Ok(Escape::Pass));

    assert_eq!(*state.tree(), before);
}

#[test]
fn the_draft_and_its_reason_survive_a_session_change_and_a_page_switch() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let id = resize_id(&state);
    let (number, _) = width(&state);
    state
        .on_control(&id, Edit::Text(String::new()))
        .expect("the refusal is shown under the row");
    state
        .on_control(&number, Edit::Text("12a".to_owned()))
        .expect("the refusal is shown under the row");

    state.session_changed().expect("the page builds");

    assert_eq!(
        entry_text(&state),
        "",
        "the field keeps what the reader typed"
    );
    assert_eq!(width_draft(&state).as_deref(), Some("12a"));
    assert!(error_of(&state, RESIZE).is_some() && error(&state).is_some());
}

fn not_saved() -> ChangeFailure {
    ChangeFailure::NotSaved {
        message: "not saved".to_owned(),
        detail: "disk full".to_owned(),
    }
}

/// The Layouts rows whose minimum width was stepped up by one over a session that cannot write.
fn unsaved_step() -> (Session, Rig<RowsState<Plain>>, NodeId, u32) {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    let (id, value) = width(&state);
    *session.refuse.borrow_mut() = Some(not_saved());
    state
        .on_control(&id, Edit::Number(value + 1))
        .expect("the rows build");
    (session, state, id, value)
}

#[test]
fn an_unsaved_step_of_a_number_stays_until_its_retry_is_saved() {
    let (session, mut state, _, value) = unsaved_step();
    assert_eq!(width(&state).1, value + 1, "the asked value stays");

    state.session_changed().expect("the page builds");
    assert_eq!(
        width(&state).1,
        value + 1,
        "the saved value is still the old one"
    );

    let change = PreferencesChange::SetWindowMinimumWidth(value + 1);
    assert_eq!(
        state.change_answered(&change, &Err(not_saved())),
        [PageEffect::Realize]
    );
    assert_eq!(width(&state).1, value + 1, "a retry that fails keeps it");

    let save = |width| {
        let mut draft = session.draft.borrow_mut();
        let model = &mut draft.as_mut().expect("the session has a model").model;
        model.preferences.general.window_minimum_width = width;
    };
    save(value + 1);
    assert_eq!(
        state.change_answered(&change, &Ok(())),
        [PageEffect::Realize]
    );
    assert_eq!(width(&state).1, value + 1, "the rows show the saved value");

    save(value + 5);
    state.session_changed().expect("the page builds");
    assert_eq!(width(&state).1, value + 5, "the kept input is gone");
}

#[test]
fn an_unsaved_switch_stays_as_the_user_left_it() {
    let session = Session::default();
    let mut state = session.state(SectionId::Layouts);
    *session.refuse.borrow_mut() = Some(not_saved());
    let switches: Vec<(NodeId, NodeState)> = state
        .tree()
        .nodes()
        .filter(|node| node.kind == NodeKind::Switch && node.enabled)
        .map(|node| (node.id.clone(), node.state.clone()))
        .collect();
    assert!(!switches.is_empty(), "the rows have a switch");

    for (id, before) in switches {
        let on = before != NodeState::Checked(true);
        state
            .on_control(&id, Edit::Toggle(on))
            .expect("the rows build");
        assert_eq!(
            state.tree().get(&id).expect("the switch").state,
            NodeState::Checked(on),
            "{id}"
        );
    }
}

#[test]
fn escape_drops_an_unsaved_step_and_a_later_answer_does_not_bring_it_back() {
    let (_, mut state, id, value) = unsaved_step();

    assert_eq!(state.on_escape(), Ok(Escape::Refresh(id)));

    assert_eq!(width(&state).1, value, "the saved value shows again");
    let change = PreferencesChange::SetWindowMinimumWidth(value + 1);
    assert_eq!(state.change_answered(&change, &Err(not_saved())), []);
    assert_eq!(width(&state).1, value, "the kept input is gone");
    assert_eq!(state.on_escape(), Ok(Escape::Pass));
}
