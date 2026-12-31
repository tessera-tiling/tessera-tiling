// SPDX-License-Identifier: GPL-3.0-or-later
//! What the window reads from its coordinator: the host, the model, the shown section, the search and the trees to draw.

use super::*;
use tessera_ui::preferences::navigation::SearchPresentation;
use tessera_ui::preferences::pages::driver::active_sheet;
use tessera_ui::toolkit::event::reorder::ordered_rows;

impl WinUiApp {
    pub(super) fn hold_notice(&self, id: NodeId, held: bool) {
        let page = self.controller.borrow().page_toast_id();
        if id.key("page").is_some() {
            if let Some(toast) = page {
                self.post(WindowInput::PageToastHeld { toast, held });
            }
        } else {
            self.post(WindowInput::ToastHeld { toast: id, held });
        }
    }
    /// The controller's current host mirror.
    pub fn host(&self) -> Ref<'_, WinUiHost> {
        self.host.borrow()
    }

    /// The window's shared notices state.
    pub fn notices(&self) -> Ref<'_, NoticesState> {
        self.notices.borrow()
    }

    /// The latest confirmed model.
    #[must_use]
    pub fn model(&self) -> PreferencesModel {
        self.port.model()
    }

    /// The current localizer.
    #[must_use]
    pub fn localizer(&self) -> Rc<Localizer> {
        Rc::clone(&self.localizer.borrow())
    }

    /// The section currently shown by the controller.
    #[must_use]
    pub fn shown(&self) -> SectionId {
        self.controller.borrow().shown()
    }

    /// The sidebar sections in core display order for the current model.
    #[must_use]
    pub fn sections(&self) -> Vec<SectionId> {
        pages::navigation_entries(&self.localizer(), &self.model())
            .into_iter()
            .filter_map(|entry| SectionId::from_id(entry.slug))
            .collect()
    }

    /// The current search query held by the controller.
    #[must_use]
    pub fn search_query(&self) -> String {
        self.controller.borrow().search().to_owned()
    }

    /// Search hits for `query` against the core search index.
    #[must_use]
    pub fn search_hits(&self, query: &str) -> Vec<SearchSuggestion> {
        let mut search = NavigationSearch::default();
        search.set_query(query);
        let localizer = self.localizer();
        let index = self.search_index.borrow();
        search
            .results(&index)
            .into_iter()
            .map(|hit| SearchSuggestion {
                label: SearchPresentation::suggestion(
                    &hit.entry.label,
                    &hit.entry.section.title(&localizer),
                ),
                section: hit.entry.section,
                anchor: hit.entry.anchor,
            })
            .collect()
    }

    /// Search suggestions for the controller's current search query.
    #[must_use]
    pub fn search_suggestions(&self) -> Vec<SearchSuggestion> {
        self.search_hits(&self.search_query())
    }

    /// What the search says beside its results: the lines and buttons that open no result. They
    /// are not live here, because a region of the window speaks for the search.
    #[must_use]
    pub fn search_messages(&self) -> Vec<TreeNode> {
        self.shell_tree()
            .get(&search_node().child("popup"))
            .into_iter()
            .flat_map(|popup| &popup.children)
            .filter(|node| node.opens.is_none() && node.text.is_some())
            .map(|node| TreeNode {
                live: None,
                ..node.clone()
            })
            .collect()
    }

    /// The line at the end of a list that leaves results out ("Showing 8 of 12").
    #[must_use]
    pub fn search_note(&self) -> Option<String> {
        if self.search_suggestions().is_empty() {
            return None;
        }
        let text = self.search_messages().into_iter().next()?.text?;
        Some(text.resolve(&self.localizer()))
    }

    /// The core shell tree for the current model, shown section, badges and search state.
    #[must_use]
    pub fn shell_tree(&self) -> Tree {
        let model = self.model();
        let mut query = NavigationSearch::default();
        query.set_query(&self.search_query());
        let index = self.search_index.borrow();
        let options = ShellOptions {
            pause_reason: model.pause_reason(),
            waiting_for_answer: model.welcome.is_some(),
            badges: section_badges(&model),
            search: search_shortcut(Design::Windows).map(|shortcut| ShellSearch {
                query: &query,
                index: &index,
                shortcut,
            }),
            ..ShellOptions::default()
        };
        shell_with(
            |section| section.offered(&model),
            self.shown(),
            Some(model.tiling_enabled),
            &options,
        )
    }

    /// Window title resolved from the core shell tree.
    #[must_use]
    pub fn window_title(&self) -> String {
        let localizer = self.localizer();
        self.shell_tree()
            .root()
            .text
            .as_ref()
            .map(|text| text.resolve(&localizer))
            .unwrap_or_default()
    }

    /// Search box placeholder resolved from the core shell tree.
    #[must_use]
    pub fn search_placeholder(&self) -> String {
        let localizer = self.localizer();
        self.shell_tree()
            .get(&search_node())
            .and_then(|node| node.text.as_ref())
            .map(|text| text.resolve(&localizer))
            .unwrap_or_default()
    }

    /// Search box shortcut capsule text resolved from the core shell tree, when the query is empty.
    #[must_use]
    pub fn search_shortcut_hint(&self) -> Option<String> {
        if !SearchPresentation::overlay_hint(self.controller.borrow().search()) {
            return None;
        }
        let localizer = self.localizer();
        self.shell_tree()
            .get(&search_node().child("hint"))
            .and_then(|node| node.text.as_ref())
            .map(|text| text.resolve(&localizer))
    }

    pub(super) fn search_text_edits_query(&self, text: &str, marked: Option<usize>) -> bool {
        SearchPresentation::edits_query(self.controller.borrow().search(), text, marked)
    }

    /// The rendered page tree with the window's notices band attached.
    #[must_use]
    pub fn page_tree(&self) -> Option<TreeNode> {
        let renderer = self.renderer.borrow();
        let tree = renderer.tree()?;
        Some(tree.root().clone())
    }

    /// The row that the reader puts in order and that waits for the keyboard after a move.
    #[must_use]
    pub fn row_under_way(&self) -> Option<NodeId> {
        let host = self.host.borrow();
        let focused = host.focused().filter(|_| host.focus_under_way())?;
        let renderer = self.renderer.borrow();
        let tree = renderer.tree()?;
        tree.root().focus_target(focused)?;
        ordered_rows(tree)
            .any(|row| *focused == row.id || focused.is_under(&row.id))
            .then(|| focused.clone())
    }

    /// The controller's open question or sheet tree, if any.
    #[must_use]
    pub fn question(&self) -> Option<Tree> {
        self.controller.borrow().question().cloned()
    }

    /// The active page's own modal dialog tree (e.g. the Rules editor), if any.
    #[must_use]
    pub fn page_dialog(&self) -> Option<Tree> {
        active_sheet(None, self.controller.borrow().page()).cloned()
    }

    /// Whether any modal surface (controller question or page dialog) is open.
    #[must_use]
    pub fn has_modal(&self) -> bool {
        self.host.borrow().question_open() || self.page_dialog().is_some()
    }
}

#[test]
fn contributed_page_sheet() {
    tessera_ui_test_support::test_support::extension::assert_page_sheet(|page| {
        let tree = active_sheet(None, Some(page))?.clone();
        #[cfg(windows)]
        assert!(
            tree.root()
                .focus_target(&tree.root().id.child("close"))
                .is_some()
        );
        Some(tree.root().clone())
    });
}
