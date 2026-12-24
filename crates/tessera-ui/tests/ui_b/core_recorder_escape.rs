// SPDX-License-Identifier: GPL-3.0-or-later
//! Two Escape decisions belong to the core: Escape while a shortcut recorder
//! listens cancels the recording and shows the confirmed combination again, and Escape in the
//! window's navigation search clears a typed query. A library sends the key and acts on the
//! answer; it keeps no rule of its own about either.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::{NavigationSearch, search_node};
use tessera_ui::preferences::pages::shell::shell;
use tessera_ui::preferences::pages::shortcuts::{ShortcutsPageState, page_id};
use tessera_ui::preferences::pages::state::Escape;
use tessera_ui::toolkit::id::{NodeId, Surface};

const FOCUS: &str = "focus-main";

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn english() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

fn shortcuts() -> ShortcutsPageState {
    let model = PreferencesModel::new(&english());
    ShortcutsPageState::new(content(), english(), Box::new(move || model.clone()))
}

#[test]
fn escape_while_recording_cancels_the_recording_before_anything_else() {
    let mut state = shortcuts();
    let page = page_id(&content());
    let search = page.child("filter-row").child("search");
    let recorder = page
        .child("list")
        .keyed("row", FOCUS)
        .child("controls")
        .child("recorder");
    state.on_event(&search, Edit::Text("focus".into()));
    state.on_event(&recorder, Edit::Toggle(true));

    assert_eq!(state.on_escape(), Escape::Refresh(recorder.clone()));
    assert_eq!(state.on_escape(), Escape::Refresh(search));
    assert_eq!(state.on_escape(), Escape::Pass);
}

#[test]
fn a_recording_that_ended_leaves_escape_to_the_rest_of_the_page() {
    let mut state = shortcuts();
    let recorder = page_id(&content())
        .child("list")
        .keyed("row", FOCUS)
        .child("controls")
        .child("recorder");

    state.on_event(&recorder, Edit::Toggle(true));
    state.on_event(&recorder, Edit::Toggle(false));
    assert_eq!(state.on_escape(), Escape::Pass, "focus left the recorder");

    state.on_event(&recorder, Edit::Toggle(true));
    state.on_event(&recorder, Edit::Text("<Control><Alt>j".into()));
    assert_eq!(state.on_escape(), Escape::Pass, "the combination ended it");
}

#[test]
fn escape_while_recording_drops_the_refusal_under_the_row() {
    let mut state = shortcuts();
    let row = page_id(&content()).child("list").keyed("row", FOCUS);
    let recorder = row.child("controls").child("recorder");
    state.on_event(&recorder, Edit::Text("j".into()));
    assert!(state.tree().get(&row.child("refusal")).is_some());

    state.on_event(&recorder, Edit::Toggle(true));
    assert_eq!(state.on_escape(), Escape::Refresh(recorder.clone()));
    assert!(state.tree().get(&row.child("refusal")).is_none());
    assert_eq!(
        state.focus_return(),
        Some(&recorder),
        "the focus stays in the row"
    );
    assert_eq!(state.on_escape(), Escape::Pass, "nothing was left to drop");
    assert_eq!(state.focus_return(), None, "the next input replaces it");
}

#[test]
fn navigation_search_escape_clears_the_query_then_passes() {
    let mut search = NavigationSearch::default();
    assert_eq!(search.on_escape(), Escape::Pass, "nothing typed");

    search.set_query("mouse");
    assert_eq!(search.on_escape(), Escape::Refresh(search_node()));
    assert_eq!(search.query(), "");
    assert!(search.hint_visible(), "the field shows the hint again");
    assert_eq!(search.on_escape(), Escape::Pass);
}

#[test]
fn the_search_node_is_the_one_the_window_shell_declares() {
    let tree = shell(|_| true, SectionId::Session, None);
    assert!(tree.get(&search_node()).is_some());
}

#[test]
fn escape_after_change_cancels_the_recording_and_keeps_the_combination() {
    let mut state = shortcuts();
    let controls = page_id(&content())
        .child("list")
        .keyed("row", FOCUS)
        .child("controls");
    let recorder = controls.child("recorder");
    let before = state.tree().get(&recorder).map(|node| node.state.clone());

    state.on_event(&controls.child("change"), Edit::Press);
    assert!(state.tree().get(&controls.child("cancel")).is_some());

    assert_eq!(state.on_escape(), Escape::Refresh(recorder.clone()));
    assert!(state.tree().get(&controls.child("change")).is_some());
    assert!(state.tree().get(&controls.child("cancel")).is_none());
    assert_eq!(
        state.tree().get(&recorder).map(|node| node.state.clone()),
        before
    );
}
