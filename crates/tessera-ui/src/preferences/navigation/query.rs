// SPDX-License-Identifier: GPL-3.0-or-later
//! The query of the navigation search: state the core holds, so a library sends the typed text
//! as an edit and draws what this answers, never reads its field back.

use super::{SearchIndex, SearchMatch};
use crate::toolkit::id::{NodeId, Surface};
use crate::view_model::pages::Escape;

/// The node of the search field in the window's sidebar, the one `shell` declares.
pub fn search_node() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("sidebar")
        .child("search")
}

/// The clear mark of the search field: declared while a query is typed.
pub fn search_clear_node() -> NodeId {
    search_node().child("clear")
}

/// The navigation search query and what follows from it.
#[derive(Clone, Debug, Default)]
pub struct NavigationSearch {
    query: String,
}

impl NavigationSearch {
    /// The typed text arrives as an edit.
    pub fn set_query(&mut self, query: &str) {
        self.query = query.to_owned();
    }

    /// Escape in the search field: a typed query is cleared and the answer is the field, which
    /// the library refreshes to show it empty; with nothing typed the Escape goes on
    /// ([`Escape::Pass`]) and the window closes.
    pub fn on_escape(&mut self) -> Escape {
        if self.query.is_empty() {
            return Escape::Pass;
        }
        self.query.clear();
        Escape::Refresh(search_node())
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    /// The shortcut capsule stays beside the field whatever is typed
    /// it: the clear mark ([`search_clear_node`]) comes next to it, never in its place.
    pub fn hint_visible(&self) -> bool {
        true
    }

    /// A press on the clear mark empties the query; `true` when `node` is that mark and there
    /// was something to clear, so the library refreshes the field.
    pub fn on_clear(&mut self, node: &NodeId) -> bool {
        let is_clear =
            *node == search_clear_node() || *node == search_node().child("popup").child("clear");
        if !is_clear || self.query.is_empty() {
            return false;
        }
        self.query.clear();
        true
    }

    /// A blank query shows no results and no count.
    pub fn is_blank(&self) -> bool {
        self.query.trim().is_empty()
    }

    /// The results of the query; none while it is blank.
    pub fn results(&self, index: &SearchIndex) -> Vec<SearchMatch> {
        index.search(&self.query)
    }

    /// The results of the query together with the total match count before truncation.
    pub fn results_with_total(&self, index: &SearchIndex) -> (Vec<SearchMatch>, usize) {
        index.search_with_total(&self.query)
    }
}
