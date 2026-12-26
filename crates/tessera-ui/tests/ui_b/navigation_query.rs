// SPDX-License-Identifier: GPL-3.0-or-later
//! The navigation search query is core state: the typed text arrives as an edit, the results
//! and the visibility of the shortcut hint come from it, so no library reads its field back.

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{NavigationSearch, build_search_index};

#[test]
fn the_hint_stays_while_the_query_is_typed() {
    let mut search = NavigationSearch::default();
    assert!(search.hint_visible());
    search.set_query("mouse");
    assert_eq!(search.query(), "mouse");
    assert!(search.hint_visible());
    search.set_query("");
    assert!(search.hint_visible());
}

#[test]
fn only_an_empty_search_leaves_the_overlay_slot_free() {
    let mut search = NavigationSearch::default();
    for query in ["", "mouse", " ", ""] {
        search.set_query(query);
        assert_eq!(search.overlay_hint_visible(), query.is_empty(), "{query:?}");
    }
}

#[test]
fn blank_query_has_no_results_and_a_typed_one_asks_the_index() {
    let index = build_search_index(&Localizer::with_locale("en"));
    let mut search = NavigationSearch::default();
    search.set_query("   ");
    assert!(search.results(&index).is_empty());
    search.set_query("mouse");
    assert_eq!(search.results(&index).len(), index.search("mouse").len());
    assert!(!search.results(&index).is_empty());
}
