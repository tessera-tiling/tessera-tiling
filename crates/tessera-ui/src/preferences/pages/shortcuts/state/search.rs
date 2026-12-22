// SPDX-License-Identifier: GPL-3.0-or-later
//! The search anchors, the filter choices and revealing a command.

use super::*;

impl ShortcutsPageState {
    /// Every search anchor of the page and the node that answers it, in the order a library
    /// registers them: the search field, each filter chip, the toggle of the base
    /// combinations, the box of each modifier of each base combination and the recorder of
    /// each command the page lists. The page names them in its tree; a library looks one up
    /// instead of repeating the prefixes.
    pub fn anchors(&self) -> Vec<(String, NodeId)> {
        let page = page_id(&self.parent);
        let search = (SEARCH_ANCHOR.to_owned(), search_id(&page));
        let chips = shortcut_filter_choices(&self.rows)
            .into_iter()
            .map(|filter| {
                (
                    super::super::chip_anchor(filter),
                    chip_id(&page, filter_key(filter)),
                )
            })
            .collect::<Vec<_>>();
        let bases = [(BASES_ANCHOR.to_owned(), page.child("bases").child("toggle"))];
        let keys = (1..=BASE_GROUP_COUNT).flat_map(|number| {
            BASE_KEYS.map(|(key, _)| {
                (
                    base_key_anchor(number, key),
                    base_key_id(&page, number, key),
                )
            })
        });
        let rows = self
            .tree
            .get(&page.child("list"))
            .into_iter()
            .flat_map(|list| &list.children)
            .filter_map(|row| {
                let command = row.id.key("row")?;
                Some((
                    command_anchor(command),
                    super::super::recorder_id(&page, command),
                ))
            });
        std::iter::once(search)
            .chain(chips)
            .chain(bases)
            .chain(keys)
            .chain(rows)
            .collect()
    }

    /// The choices of the group filter, in order: Main, each subject that has commands, All
    /// and Conflicts with its count.
    pub fn filter_choices(&self) -> Vec<(ShortcutFilter, String)> {
        let conflicts = self
            .rows
            .iter()
            .filter(|row| row.conflict.is_some())
            .count();
        shortcut_filter_choices(&self.rows)
            .into_iter()
            .map(|filter| (filter, filter.caption(&self.localizer, conflicts)))
            .collect()
    }

    pub(super) fn reload(&mut self) {
        let saved = (self.snapshot)();
        self.unsaved.follow_model(&self.saved, &saved);
        self.model = saved.clone();
        self.unsaved.apply(&mut self.model);
        self.saved = saved;
        self.rows = describe_command_shortcuts(&self.localizer, &self.model);
    }

    /// The search result names `anchor`: the fold of the page that holds the row opens, and a
    /// command row the filter or the search hides comes back (the filter goes to All, the
    /// search is cleared); then the page is drawn again. `false` when nothing hides the row.
    pub fn reveal(&mut self, anchor: &str) -> bool {
        let mut shown = self.state.folds.open_for_anchor(&self.tree, anchor);
        if let Some(command) = anchor_command(anchor)
            && self.rows.iter().any(|row| row.command == command)
            && self.recorder(command).is_none()
        {
            self.state.filter = ShortcutFilter::All;
            self.state.query.clear();
            shown = true;
        }
        if shown {
            self.rebuild();
        }
        shown
    }
}
