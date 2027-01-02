// SPDX-License-Identifier: GPL-3.0-or-later
//! Escape on a Preferences page is the core's to decide: the library sends the
//! one neutral event, and the page answers what it dropped (a draft, an editor) or that it
//! holds nothing, and the window closes. The page owns the drafts; the library keeps no
//! "last edited control" and no rule of its own.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::preferences::pages::rules::{self, RulesPageState};
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::state::{Escape, RowsState};
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel, RulesState};
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::PreferencesDraft;
use tessera_ui_test_support::test_support::session::Rig;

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

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn content() -> NodeId {
    window().child("content")
}

fn localizer() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

/// The control of the row `row` of `tree`: the node a peer sends the input to.
fn control(tree: &Tree, row: &str, kind: NodeKind) -> NodeId {
    tree.nodes()
        .find(|node| node.kind == kind && node.id.key("row") == Some(row))
        .unwrap_or_else(|| panic!("the page has a {kind:?} for {row}"))
        .id
        .clone()
}

/// What the box of the number row `row` shows in place of its value.
fn number_draft(tree: &Tree, row: &str) -> Option<String> {
    let id = control(tree, row, NodeKind::Number);
    match &tree.get(&id).expect("declared").state {
        NodeState::Number(number) => number.draft.clone(),
        other => panic!("{row} is a number: {other:?}"),
    }
}

/// Whether the page shows a reason under the row `row`.
fn refused(tree: &Tree, row: &str) -> bool {
    tree.nodes()
        .any(|node| node.kind == NodeKind::Feedback && node.id.key("row") == Some(row))
}

type Sent = Rc<std::cell::RefCell<Vec<PreferencesChange>>>;

fn rows(section: SectionId) -> (Rig<RowsState<Plain>>, Sent) {
    let sent = Sent::default();
    let log = Rc::clone(&sent);
    let draft = PreferencesDraft::for_locale("en");
    let state = RowsState::new(
        content(),
        section,
        localizer(),
        Box::new(move || draft.clone()),
    )
    .expect("the page builds");
    let state = Rig::over(state, move |change| {
        log.borrow_mut().push(change);
        Ok(())
    });
    (state, sent)
}

#[test]
fn rows_escape_drops_the_draft_and_names_the_control_to_show_the_stored_value() {
    let (mut state, sent) = rows(SectionId::Layouts);
    let id = control(state.tree(), WIDTH, NodeKind::Number);
    state
        .on_control(&id, Edit::Text("12a".to_owned()))
        .expect("a typed refusal is shown under the row");
    assert_eq!(number_draft(state.tree(), WIDTH).as_deref(), Some("12a"));

    assert_eq!(state.on_escape(), Ok(Escape::Refresh(id)));

    assert_eq!(number_draft(state.tree(), WIDTH), None);
    assert!(!refused(state.tree(), WIDTH));
    assert!(sent.borrow().is_empty(), "nothing reaches the session");
}

#[test]
fn rows_escape_with_no_draft_passes_to_the_window() {
    let (mut state, _) = rows(SectionId::Layouts);
    let before = state.tree().clone();

    assert_eq!(state.on_escape(), Ok(Escape::Pass));

    assert_eq!(*state.tree(), before);
}

#[test]
fn rows_escape_drops_one_draft_at_a_time_the_latest_first() {
    let (mut state, _) = rows(SectionId::Layouts);
    let width = control(state.tree(), WIDTH, NodeKind::Number);
    let resize = control(state.tree(), RESIZE, NodeKind::Number);
    state
        .on_control(&width, Edit::Text("12a".to_owned()))
        .unwrap();
    state
        .on_control(&resize, Edit::Text(String::new()))
        .unwrap();

    assert_eq!(state.on_escape(), Ok(Escape::Refresh(resize)));
    assert!(
        number_draft(state.tree(), WIDTH).is_some(),
        "the other draft stays"
    );
    assert_eq!(state.on_escape(), Ok(Escape::Refresh(width)));
    assert_eq!(state.on_escape(), Ok(Escape::Pass));
}

#[test]
fn rows_escape_forgets_a_draft_the_session_confirmed() {
    let (mut state, _) = rows(SectionId::Layouts);
    let width = control(state.tree(), WIDTH, NodeKind::Number);
    state
        .on_control(&width, Edit::Text("12a".to_owned()))
        .unwrap();
    state.on_control(&width, Edit::Number(700)).unwrap();

    assert_eq!(state.on_escape(), Ok(Escape::Pass));
}

fn layouts() -> LayoutsPageState<Plain> {
    let draft = PreferencesDraft::for_locale("en");
    LayoutsPageState::new(content(), localizer(), Box::new(move || draft.clone()))
        .expect("the page builds")
}

#[test]
fn layouts_escape_drops_the_draft_and_names_the_control() {
    let mut state = layouts();
    let id = control(state.tree(), WIDTH, NodeKind::Number);
    state.on_event(&id, Edit::Text("12a".to_owned()));
    assert_eq!(number_draft(state.tree(), WIDTH).as_deref(), Some("12a"));

    assert_eq!(state.on_escape(), Escape::Refresh(id));

    assert_eq!(number_draft(state.tree(), WIDTH), None);
    assert!(!refused(state.tree(), WIDTH));
}

#[test]
fn layouts_escape_with_no_draft_passes_to_the_window() {
    let mut state = layouts();
    let before = state.tree().clone();

    assert_eq!(state.on_escape(), Escape::Pass);

    assert_eq!(*state.tree(), before);
}

fn application() -> (Rig<SettingsState<Plain>>, Sent) {
    let sent = Sent::default();
    let log = Rc::clone(&sent);
    let mut draft = PreferencesDraft::for_locale("en");
    // The HUD style is the one that shows the number box of the duration.
    draft.model.preferences.general.notification_style = NotificationStyle::Hud;
    let state = SettingsState::new(
        content(),
        SectionId::Application,
        localizer(),
        Box::new(move || draft.clone()),
    )
    .expect("the page builds");
    let state = Rig::new(state, move |change| {
        log.borrow_mut().push(change);
        Ok(())
    });
    (state, sent)
}

/// The row of the first number box of the Application page.
fn first_number(tree: &Tree) -> (String, NodeId) {
    let node = tree
        .nodes()
        .find(|node| node.kind == NodeKind::Number && node.id.key("row").is_some())
        .expect("the Application page has a number box");
    (
        node.id.key("row").expect("keyed").to_owned(),
        node.id.clone(),
    )
}

#[test]
fn settings_escape_drops_the_draft_and_names_the_control() {
    let (mut state, sent) = application();
    let (row, id) = first_number(state.tree());
    state.on_event(&id, Edit::Text("12a".to_owned()));
    assert_eq!(number_draft(state.tree(), &row).as_deref(), Some("12a"));

    assert_eq!(state.on_escape(), Ok(Escape::Refresh(id)));

    assert_eq!(number_draft(state.tree(), &row), None);
    assert!(!refused(state.tree(), &row));
    assert!(sent.borrow().is_empty(), "nothing reaches the session");
}

#[test]
fn settings_escape_with_no_draft_passes_to_the_window() {
    let (mut state, _) = application();
    let before = state.tree().clone();

    assert_eq!(state.on_escape(), Ok(Escape::Pass));

    assert_eq!(*state.tree(), before);
}

fn rules_page() -> (Rig<RulesPageState>, Sent) {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.floating.float_small_windows = true;
    model.floating.small_window_threshold = 420;
    let sent = Sent::default();
    let log = Rc::clone(&sent);
    let state = RulesState::new(
        model.clone(),
        localizer(),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let page = RulesPageState::new(window(), state, Box::new(move || model.clone()));
    let page = Rig::new(page, move |change| {
        log.borrow_mut().push(change);
        Ok(())
    });
    (page, sent)
}

fn threshold() -> NodeId {
    rules::page_id(&content())
        .child("others")
        .child("card")
        .child("small-windows")
        .child("threshold")
}

fn limit_draft(page: &RulesPageState) -> Option<String> {
    match &page.tree().get(&threshold()).expect("declared").state {
        NodeState::Number(number) => number.draft.clone(),
        other => panic!("the limit is a number: {other:?}"),
    }
}

#[test]
fn rules_escape_drops_the_draft_of_the_limit_and_names_the_box() {
    let (mut page, sent) = rules_page();
    page.on_event(&threshold(), Edit::Text("4x".to_owned()));
    assert_eq!(limit_draft(&page).as_deref(), Some("4x"));

    assert_eq!(page.on_escape(), Escape::Refresh(threshold()));

    assert_eq!(limit_draft(&page), None);
    assert!(sent.borrow().is_empty());
}

#[test]
fn rules_escape_closes_the_open_editor_and_drops_its_draft() {
    let (mut page, sent) = rules_page();
    page.on_event(&rules::new_id(&rules::page_id(&content())), Edit::Press);
    assert!(page.dialog().is_some());

    assert_eq!(page.on_escape(), Escape::Closed);

    assert!(page.dialog().is_none());
    assert!(
        page.focus_return().is_some(),
        "the focus goes back to the opener"
    );
    assert!(sent.borrow().is_empty(), "nothing is saved");
}

#[test]
fn rules_escape_with_nothing_open_passes_to_the_window() {
    let (mut page, _) = rules_page();
    let before = page.tree().clone();

    assert_eq!(page.on_escape(), Escape::Pass);

    assert_eq!(*page.tree(), before);
}
