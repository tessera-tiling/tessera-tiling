// SPDX-License-Identifier: GPL-3.0-or-later
//! The search of the window: the keys that start it and the result Return opens.

use tessera_ui::Design;
use tessera_ui::preferences::navigation::{
    NavigationSearch, build_search_index, result_to_open, search_node, starts_search,
};
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::recorder::RawKeyStroke;

use super::Host;

/// The design whose search keys the field shows ("Ctrl K") on every system.
pub(super) const SEARCH_KEYS: Design = Design::Gnome;

impl Host {
    /// A press with Control or Command: the core says whether it starts the search.
    pub(crate) fn chord(&mut self, stroke: &RawKeyStroke) {
        // The narrow window has no search field.
        if !self.welcome.active
            && !self.compact()
            && starts_search(
                SEARCH_KEYS,
                stroke,
                self.controller.recording(),
                self.controller.asks(),
            )
        {
            (self.services.focus)(search_node());
        }
    }

    /// Opens the search result the core says Return opens.
    pub(super) fn open_result(&mut self) {
        let mut query = NavigationSearch::default();
        query.set_query(self.controller.search());
        let model = (self.session.snapshot_provider)();
        let index = build_search_index(&self.session.spoken()).offered(&model);
        if let Some(hit) = result_to_open(&query.results(&index), None) {
            self.handle_input(WindowInput::SearchHit {
                section: hit.entry.section,
                anchor: hit.entry.anchor.clone(),
            });
        }
    }
}
