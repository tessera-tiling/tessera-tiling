// SPDX-License-Identifier: GPL-3.0-or-later
//! What stands around the page of the iced window.

use super::search::SEARCH_KEYS;
use super::*;
use tessera_ui::preferences::navigation::{NavigationSearch, build_search_index, search_shortcut};
use tessera_ui::preferences::pages::shell::{
    ShellOptions, ShellSearch, section_badges, shell_with,
};
use tessera_ui::toolkit::component::Symbol;

impl Host {
    /// The shell the core declares around the page: the header with the organization switch,
    /// the sidebar with its search, captions, rows and badges, and the compact selector.
    pub(super) fn shell_tree(&self) -> Tree {
        let model = (self.session.snapshot_provider)();
        let localizer = self.session.spoken();
        let mut query = NavigationSearch::default();
        query.set_query(self.controller.search());
        let index = build_search_index(&localizer).offered(&model);
        let options = ShellOptions {
            pause_reason: model.pause_reason(),
            waiting_for_answer: model.welcome.is_some(),
            integration_reason: model.debug.integration_reason(),
            badges: section_badges(&model),
            search: search_shortcut(SEARCH_KEYS).map(|shortcut| ShellSearch {
                query: &query,
                index: &index,
                shortcut,
            }),
            ..ShellOptions::default()
        };
        shell_with(
            |section| section.offered(&model),
            self.controller.shown(),
            Some(model.tiling_enabled),
            &options,
        )
    }

    /// The sections the sidebar lists, top to bottom, as the shell declares them.
    pub(super) fn sections(&self) -> Vec<SectionId> {
        let shell = self.shell_tree();
        shell
            .get(&nav::list_id())
            .into_iter()
            .flat_map(|list| &list.children)
            .filter_map(|row| match (row.kind, row.symbol) {
                (NodeKind::NavItem, Some(Symbol::Section(section))) => Some(section),
                _ => None,
            })
            .collect()
    }
}
