// SPDX-License-Identifier: GPL-3.0-or-later
//! Escape in the search field of the Areas and Shortcuts pages is the core's to decide
//!: a search text is dropped and the library shows the core value again; with
//! nothing to drop the Escape goes on, and the window closes.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::areas::page_id as areas_page_id;
use tessera_ui::preferences::pages::areas_state::AreasPageState;
use tessera_ui::preferences::pages::shortcuts::{ShortcutsPageState, page_id};
use tessera_ui::preferences::pages::state::Escape;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::toolkit::component::NodeState;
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

fn areas() -> AreasPageState {
    let model = PreferencesModel::new(&english());
    AreasPageState::new(
        content(),
        Box::new(move || (model.clone(), OpenWindows::Listed(Vec::new()))),
    )
}

fn shortcuts() -> ShortcutsPageState {
    let model = PreferencesModel::new(&english());
    ShortcutsPageState::new(content(), english(), Box::new(move || model.clone()))
}

#[test]
fn areas_escape_drops_the_search_then_passes() {
    let mut state = areas();
    let search = areas_page_id(&content()).child("head").child("search");
    state.on_event(&search, Edit::Text("fire".into()));

    assert_eq!(state.on_escape(), Escape::Refresh(search.clone()));
    assert_eq!(
        state.tree().get(&search).expect("declared").state,
        NodeState::Text(String::new()),
        "the tree shows the empty search"
    );
    assert_eq!(state.on_escape(), Escape::Pass);
}

#[test]
fn shortcuts_escape_drops_the_search_then_passes() {
    let mut state = shortcuts();
    let search = page_id(&content()).child("filter-row").child("search");
    state.on_event(&search, Edit::Text("focus".into()));

    assert_eq!(state.on_escape(), Escape::Refresh(search.clone()));
    assert_eq!(
        state.tree().get(&search).expect("declared").state,
        NodeState::Text(String::new()),
        "the tree shows the empty search"
    );
    assert_eq!(state.on_escape(), Escape::Pass);
}

#[test]
fn shortcuts_escape_drops_a_refused_combination_before_the_search() {
    let mut state = shortcuts();
    let page = page_id(&content());
    let search = page.child("filter-row").child("search");
    let row = page.child("list").keyed("row", FOCUS);
    let recorder = row.child("controls").child("recorder");
    let refusal = row.child("refusal");
    state.on_event(&search, Edit::Text("focus".into()));
    state.on_event(&recorder, Edit::Text("j".into()));
    assert!(
        state.tree().get(&refusal).is_some(),
        "the grammar refused it"
    );

    assert_eq!(state.on_escape(), Escape::Refresh(recorder));
    assert!(state.tree().get(&refusal).is_none(), "the reason is gone");
    assert_eq!(state.on_escape(), Escape::Refresh(search));
    assert_eq!(state.on_escape(), Escape::Pass);
}
